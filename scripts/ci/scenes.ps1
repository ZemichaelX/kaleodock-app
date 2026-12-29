# Scenes on a real Windows desktop, in the installed dock: the real keys
# (Alt+1 to Alt+7, Alt+0) switch them, each has its own widgets, Alt+0
# brings the Desktop back exactly as it was, and Do Not Disturb from a Scene
# is Kaleo's own change: put back when the Scene is left and on every way
# out, unless it was the user's (docs/decisions.md). A Scene also turns on
# by itself, with an app and at a time, and goes again. Windows' setting is
# read back through the same shell object its own button uses. Exits
# non-zero on any failure.
#
# Also: a pin made as the Scene changes stays with its own Scene, a switch
# that can't be saved isn't made, off by hand stays off until the Scene is
# left, and End task in the middle of switching leaves the Desktop, the
# pins, Do Not Disturb and the taskbar as they were at the start.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Toast.ps1"
. "$PSScriptRoot\FullWindow.ps1"
Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Add-Type -Path (Join-Path $PSScriptRoot 'Quiet.cs')
. "$PSScriptRoot\SavedQuiet.ps1"
Add-Type -Namespace KaleoCi -Name SceneKeys -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
'@

$Off = 'Microsoft.QuietHoursProfile.Unrestricted'
$Priority = 'Microsoft.QuietHoursProfile.PriorityOnly'
$SettingsFile = Join-Path $script:DataDir 'settings.json'
# Windows' Do Not Disturb service sometimes takes about 120 s to answer a
# new process on GitHub's runner (quiet.ps1), so waits for it may be longer
# there. Every check after a wait is as strict as ever.
$QuietWaitMs = if ($env:GITHUB_ACTIONS -eq 'true') { 150000 } else { 30000 }

$results = [System.Collections.Generic.List[object]]::new()
function Record([string]$Name, [scriptblock]$Body) {
    Write-Host "::group::$Name"
    $before = if (Test-Path $SettingsFile) { Get-Content $SettingsFile -Raw } else { $null }
    $broken = $false
    try {
        & $Body
        $results.Add([pscustomobject]@{ Test = $Name; Result = 'pass'; Detail = '' })
        Write-Host "PASS $Name"
    } catch {
        $broken = $true
        $results.Add([pscustomobject]@{ Test = $Name; Result = 'FAIL'; Detail = "$_" })
        Write-Host "::error::FAIL $Name : $_"
        if (Test-Path $script:LogFile) { Get-Content $script:LogFile -Tail 80 | ForEach-Object { Write-Host "  log: $_" } }
    } finally {
        Get-Process kaleo-dock -ErrorAction SilentlyContinue | Stop-Process -Force
        Start-Sleep -Milliseconds 500
        if (Test-Path $script:Watchdog) { Start-Process -FilePath $script:Watchdog -ArgumentList '--restore' -Wait -NoNewWindow }
        # A case that broke off can leave its Scene on. The next one starts
        # from what this one found, so one fault is red once, not three times
        # (run 51793807572). A case that passed leaves what it leaves.
        if ($broken -and $null -ne $before) {
            Set-Content -Path $SettingsFile -Value $before -Encoding utf8NoBOM -NoNewline
            Write-Host '  the settings are as they were before this case'
        }
        Write-Host '::endgroup::'
    }
}
function Assert([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }

# Null while the file is being replaced.
function Read-Settings { try { Get-Content $SettingsFile -Raw | ConvertFrom-Json } catch { $null } }

# The same values with every object's names in one order: which one the file
# has first says nothing, and the app and this script need not agree on it.
function Get-Ordered($Value) {
    if ($Value -is [array]) { return , @($Value | ForEach-Object { Get-Ordered $_ }) }
    if ($Value -isnot [pscustomobject]) { return $Value }
    $sorted = [ordered]@{}
    foreach ($name in @($Value.PSObject.Properties.Name | Sort-Object)) { $sorted[$name] = Get-Ordered $Value.$name }
    return [pscustomobject]$sorted
}

# What is on screen, to compare: the pins and the widgets with their places.
function Get-Look { $now = Read-Settings; ConvertTo-Json (Get-Ordered @($now.apps.pinned, $now.widgets.items)) -Depth 8 -Compress }

# Alt and a number, as a person presses them.
function Send-SceneKey([int]$Number) {
    $key = [byte](0x30 + $Number)
    [KaleoCi.SceneKeys]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.SceneKeys]::keybd_event($key, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 30
    [KaleoCi.SceneKeys]::keybd_event($key, 0, 2, [UIntPtr]::Zero)
    [KaleoCi.SceneKeys]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
}

function Switch-Scene([int]$Number, $Expected) {
    Send-SceneKey $Number
    Wait-Until -TimeoutMs 10000 -What "Alt+$Number is saved" -Condition {
        $now = Read-Settings
        $null -ne $now -and $now.scenes.on -eq $Expected
    } | Out-Null
}

function Wait-Profile([string]$Wanted, [string]$What, [int]$TimeoutMs = $QuietWaitMs) {
    try {
        Wait-Until -TimeoutMs $TimeoutMs -What $What -Condition { ([KaleoCi.Quiet]::Get() -eq $Off) -eq ($Wanted -eq $Off) } | Out-Null
    } catch {
        Write-Host "  not in time: $What"
        Show-Quiet
        throw
    }
    Write-Host "  Windows' Do Not Disturb: $([KaleoCi.Quiet]::Get()) ($What)"
}

# The dock, with its keys held and Do Not Disturb read.
function Start-SceneDock {
    $at = Get-LogLength
    $run = Start-Dock $script:Dock
    Wait-Until -TimeoutMs $QuietWaitMs -What 'quiet ready' -Condition { (Read-LogSince $at) -match 'quiet: ready' } | Out-Null
    Wait-Until -TimeoutMs 10000 -What 'the keys' -Condition { (Read-LogSince $at) -match 'scenes: Alt\+1' } | Out-Null
    $line = (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'scenes: Alt\+1' } | Select-Object -First 1
    Write-Host "  log | $("$line".Trim())"
    Assert ("$line" -match 'taken=\[\]') 'every key should be free on a runner'
    return $run
}

function Save-Screen([string]$Name) {
    $screen = Get-MonitorRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock'))
    $bitmap = Get-ScreenBitmap $screen.Left $screen.Top ($screen.Right - $screen.Left) ($screen.Bottom - $screen.Top)
    $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
}

$null = Install-Dock $Installer
$script:Dock = Find-InstalledDock
$script:Watchdog = Join-Path (Split-Path $script:Dock) 'kaleo-watchdog.exe'
$userProfile = [KaleoCi.Quiet]::Get()

# The settings come with the first start; then a widget of the user's own.
$first = Start-Dock $script:Dock
Wait-Until -What 'settings.json' -Condition { $null -ne (Read-Settings) } | Out-Null
Stop-Dock $script:Dock $first.Process
# Before the first toast is looked at, with no dock running.
Start-UiAutomation
$settings = Read-Settings
$settings.widgets.items = @([pscustomobject]@{ id = 1; kind = 'stickyNote'; size = 'M'; x = 24; y = 24 })
Set-Content -Path $SettingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM

$WayBack = 'Alt+0 goes back to your desktop.'

# Tester round 1W: someone who hits Alt+1 by accident finds another desktop.
Record 'The first Scene by its key says how to go back, once' {
    [KaleoCi.Quiet]::Set($Off)
    $run = Start-SceneDock
    $at = Get-LogLength
    Switch-Scene 1 'focus'
    Wait-Until -TimeoutMs 10000 -What 'the toast' -Condition { (Get-Toast) -ne [IntPtr]::Zero } | Out-Null
    Wait-Until -TimeoutMs 5000 -What 'its words' -Condition { (Get-ToastNames | ForEach-Object { $_.Current.Name }) -contains $WayBack } | Out-Null
    Save-Screen 'first-key'
    Assert ((Read-Settings).scenes.keyHint -eq $true) 'that it was said should be saved'
    Send-ToastClick 'Go back'
    Wait-Until -TimeoutMs 10000 -What 'the Desktop, by Go back' -Condition { $now = Read-Settings; $null -ne $now -and $null -eq $now.scenes.on } | Out-Null
    Wait-Until -TimeoutMs 5000 -What 'the toast gone' -Condition { (Get-Toast) -eq [IntPtr]::Zero } | Out-Null
    # The second doesn't, nor the first after a restart.
    Switch-Scene 4 'chill'
    Start-Sleep -Seconds 4
    Switch-Scene 0 $null
    Assert ((Get-ToastsSince $at) -eq 1) "one toast in all, there were $(Get-ToastsSince $at)"
    Stop-Dock $script:Dock $run.Process
    $run = Start-SceneDock
    $at = Get-LogLength
    Switch-Scene 1 'focus'
    Start-Sleep -Seconds 4
    Assert ((Get-ToastsSince $at) -eq 0) 'no toast after a restart'
    Switch-Scene 0 $null
    Stop-Dock $script:Dock $run.Process
}

Record 'The first Scene''s toast turns the keys off, and goes back to the Desktop' {
    $now = Read-Settings
    $now.scenes.PSObject.Properties.Remove('keyHint')
    Set-Content -Path $SettingsFile -Value ($now | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    $run = Start-SceneDock
    Switch-Scene 1 'focus'
    Send-ToastClick 'Turn these keys off'
    Wait-Until -TimeoutMs 10000 -What 'the keys off in the settings' -Condition { $now = Read-Settings; $null -ne $now -and $now.scenes.keys -eq $false -and $null -eq $now.scenes.on } | Out-Null
    Start-Sleep -Seconds 1
    Send-SceneKey 4
    Start-Sleep -Seconds 2
    Assert ($null -eq (Read-Settings).scenes.on) 'Alt+4 should do nothing with the keys off'
    Stop-Dock $script:Dock $run.Process
    # The keys back, for the cases after this one.
    $now = Read-Settings
    $now.scenes.keys = $true
    Set-Content -Path $SettingsFile -Value ($now | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
}

Record 'Alt+1 puts the Desktop away, Alt+0 brings it back as it was' {
    [KaleoCi.Quiet]::Set($Off)
    $run = Start-SceneDock
    # The widgets sit under every app, the runner's terminal included.
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Start-Sleep -Milliseconds 1500
    $before = Get-Look
    Save-Screen 'desktop'
    $desktopPins = @((Read-Settings).apps.pinned | ForEach-Object name)
    $startMenu = @((New-Object -ComObject Shell.Application).NameSpace('shell:AppsFolder').Items() | ForEach-Object Name)
    $apps = @{
        focus  = 'Google Chrome', 'Visual Studio Code', 'Notion', 'Spotify'
        chill  = 'Spotify', 'Google Chrome', 'Figma'
        code   = 'Visual Studio Code', 'Google Chrome', 'Notion', 'Spotify'
        create = 'Figma', 'Google Chrome', 'Spotify', 'Notion'
    }
    $since = Get-LogLength
    # Without the GitHub App's ID the build can't sign in there, and Code comes without GitHub's two.
    $code = if ($env:KALEO_GITHUB_CLIENT_ID) { 'cpu,clock,githubPulls,githubChecks' } else { 'cpu,clock' }
    foreach ($scene in @(@(1, 'focus', 'focus,nextEvent'), @(4, 'chill', 'nowPlaying,weather'), @(6, 'code', $code), @(7, 'create', 'nowPlaying,focus,colourPicker'))) {
        Switch-Scene $scene[0] $scene[1]
        $kinds = @((Read-Settings).widgets.items | ForEach-Object kind) -join ','
        Assert ($kinds -eq $scene[2]) "$($scene[1]) should start with $($scene[2]), it has $kinds"
        # Its apps the Start menu lists, or else the Desktop's.
        $listed = @($apps[$scene[1]] | Where-Object { $_ -in $startMenu })
        $wanted = if ($listed) { $listed } else { $desktopPins }
        # They come a moment after the switch, once Windows has listed them.
        try { Wait-Until -What "$($scene[1])'s own apps" -Condition { $null -eq (Read-Settings).scenes.scenes.($scene[1]).given } | Out-Null } catch { }
        $pins = @((Read-Settings).apps.pinned | ForEach-Object name)
        Write-Host "  $($scene[1]) has: $($pins -join ', ')"
        Assert (($pins -join ',') -eq ($wanted -join ',')) "$($scene[1])'s dock should start with $($wanted -join ', ')"
        Start-Sleep -Milliseconds 1500
        Save-Screen $scene[1]
    }
    # Focus and Create, each for its own Focus widget; no other Scene.
    $timers = @([regex]::Matches((Read-LogSince $since), 'scenes: asks for its timer minutes=25 focus_widget=Some\(\d+\)'))
    Assert ($timers.Count -eq 2) "Focus and Create should each ask for their timer once, it was $($timers.Count) times"
    Switch-Scene 0 $null
    Start-Sleep -Milliseconds 1500
    Save-Screen 'desktop-again'
    Assert ((Get-Look) -eq $before) "the Desktop should be as it was: $before, now $(Get-Look)"
    Assert ([KaleoCi.Quiet]::Get() -eq $Off) 'none of these Scenes turns Do Not Disturb on'
    Stop-Dock $script:Dock $run.Process
}

Record 'Night turns Do Not Disturb on, and Alt+0 takes it back' {
    [KaleoCi.Quiet]::Set($Off)
    $run = Start-SceneDock
    Switch-Scene 5 'night'
    Wait-Profile $Priority 'on with Night'
    Switch-Scene 0 $null
    Wait-Profile $Off 'off again after it'
    Stop-Dock $script:Dock $run.Process
}

Record "Do Not Disturb the user had on stays on after a Scene" {
    [KaleoCi.Quiet]::Set($Priority)
    $run = Start-SceneDock
    Switch-Scene 5 'night'
    Start-Sleep -Seconds 3
    Switch-Scene 0 $null
    Start-Sleep -Seconds 5
    Assert ([KaleoCi.Quiet]::Get() -eq $Priority) "it was the user's, now $([KaleoCi.Quiet]::Get())"
    Stop-Dock $script:Dock $run.Process
    Start-Sleep -Seconds 2
    Assert ([KaleoCi.Quiet]::Get() -eq $Priority) "Quit should leave it, now $([KaleoCi.Quiet]::Get())"
}

Record 'End task in Night: Do Not Disturb and the taskbar come back' {
    [KaleoCi.Quiet]::Set($Off)
    $run = Start-SceneDock
    Switch-Scene 5 'night'
    Wait-Profile $Priority 'on with Night'
    Stop-Process -Id $run.Process.Id -Force
    Wait-Profile $Off 'put back by the watchdog'
    Wait-Until -TimeoutMs 15000 -What 'the taskbar' -Condition { Test-TaskbarVisible } | Out-Null
}

Record 'Night is still on at the next start, and Quit puts Do Not Disturb back' {
    [KaleoCi.Quiet]::Set($Off)
    Assert ((Read-Settings).scenes.on -eq 'night') 'the case before should have left Night on'
    $run = Start-SceneDock
    Wait-Profile $Priority 'on with Night at start'
    Stop-Dock $script:Dock $run.Process
    Wait-Profile $Off 'put back on Quit'
    Assert (Test-TaskbarVisible) 'the taskbar should be back'
    Assert (-not (Read-Settings).scenes.quietOff) "Quit's own put-back is not the user switching it off"
}

Record 'Off by hand in Night it stays off, also after a restart, until Night is left' {
    [KaleoCi.Quiet]::Set($Off)
    Assert ((Read-Settings).scenes.on -eq 'night') 'the case before should have left Night on'
    $at = Get-LogLength
    $run = Start-SceneDock
    Wait-Profile $Priority 'on with Night'
    # Once Kaleo has heard that it is on, the next switch is the user's own.
    Wait-Until -TimeoutMs $QuietWaitMs -What 'Kaleo has heard that it is on' -Condition { (Read-LogSince $at) -match 'tray: Do Not Disturb changed on=true windows=true pending=false' } | Out-Null
    [KaleoCi.Quiet]::Set($Off)
    Wait-Until -TimeoutMs $QuietWaitMs -What 'saved as off by hand' -Condition { $true -eq (Read-Settings).scenes.quietOff } | Out-Null
    Stop-Dock $script:Dock $run.Process
    $run = Start-SceneDock
    Start-Sleep -Seconds 8
    Assert ([KaleoCi.Quiet]::Get() -eq $Off) "it should stay off after a restart, now $([KaleoCi.Quiet]::Get())"
    Switch-Scene 0 $null
    Switch-Scene 5 'night'
    Wait-Profile $Priority 'on again with Night, entered anew'
    Switch-Scene 0 $null
    Wait-Profile $Off 'off after it'
    Stop-Dock $script:Dock $run.Process
}

# Each place starts with one pin of its own, so a list saved to the wrong
# one shows at once.
$Marks = [ordered]@{ desktop = 'write'; focus = 'osk'; stream = 'magnify'; night = 'perfmon'; code = 'winver' }
$Numbers = @{ desktop = 0; focus = 1; stream = 3; night = 5; code = 6 }
function New-Pin([string]$Name) {
    $exe = Join-Path $env:WINDIR "System32\$Name.exe"
    [pscustomobject]@{ name = $Name; identity = @{ exe = $exe }; launch = @{ kind = 'exe'; path = $exe } }
}
function Set-Marks {
    $settings = Read-Settings
    $settings.apps.pinned = @(New-Pin $Marks.desktop)
    $scenes = @{}
    foreach ($name in @($Marks.Keys | Where-Object { $_ -ne 'desktop' })) {
        $scenes[$name] = @{ quiet = $name -in 'stream', 'night'; set = @{ pinned = @(New-Pin $Marks[$name]); widgets = @{ items = @(); dock = @() } } }
    }
    $settings.scenes = [pscustomobject]@{ on = $null; keys = $true; scenes = $scenes }
    Set-Content -Path $SettingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
}
# The pins of every place, by name, whichever one is on.
function Get-AllPins {
    $now = Read-Settings
    $on = if ($null -eq $now.scenes.on) { 'desktop' } else { $now.scenes.on }
    $all = @{}
    foreach ($name in $Marks.Keys) {
        $pins = if ($name -eq $on) { $now.apps.pinned } elseif ($name -eq 'desktop') { $now.scenes.desktop.pinned } else { $now.scenes.scenes.$name.set.pinned }
        $all[$name] = @($pins | ForEach-Object name)
    }
    return $all
}
function Assert-Marks([string]$When) {
    $all = Get-AllPins
    foreach ($name in $Marks.Keys) {
        Write-Host "  $When, $name has: $($all[$name] -join ', ')"
        foreach ($other in $Marks.Keys) {
            $has = $all[$name] -contains $Marks[$other]
            Assert ($has -eq ($name -eq $other)) "$When, $name should have its own pin and no other's: $($all[$name] -join ', ')"
        }
    }
}

# The dock's button of the test's own app, as UI Automation has it.
function Get-CharMapPoint {
    $root = [Windows.Automation.AutomationElement]::FromHandle([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock'))
    $button = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $found = $root.FindAll([Windows.Automation.TreeScope]::Descendants, $button) | Where-Object { $_.Current.Name -match '^Character Map' } | Select-Object -First 1
    if ($null -eq $found) { return $null }
    $r = $found.Current.BoundingRectangle
    [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) }
}

Record '50 switches with a pin made or taken off in each: every Scene keeps its own pins' {
    [KaleoCi.Quiet]::Set($Off)
    Set-Marks
    $run = Start-SceneDock
    $charmap = Start-Process (Join-Path $env:WINDIR 'System32\charmap.exe') -PassThru
    try {
        Wait-Until -TimeoutMs 15000 -What 'Character Map in the dock' -Condition { $null -ne (Get-CharMapPoint) } | Out-Null
        $at = Get-LogLength
        $names = @($Marks.Keys)
        $missed = 0
        # Where each pin was made or taken off, against the Scene its menu
        # was opened in (KD-119).
        $elsewhere = @()
        $from = $null
        $seen = $at
        $check = {
            foreach ($made in [regex]::Matches((Read-LogSince $seen), 'apps: (?:un)?pinned an app place=(?:Some\((\w+)\)|None)')) {
                $where = if ($made.Groups[1].Success) { $made.Groups[1].Value.ToLowerInvariant() } else { 'desktop' }
                if ($where -ne $from) { "chosen in $from, made in $where" }
            }
        }
        for ($i = 1; $i -le 50; $i++) {
            $to = $names[$i % $names.Count]
            # The menu is open on the Scene before. By turns the click on its
            # row comes right before the key, so it is on its way while the
            # Scenes change and has to count, or well after it, when the menu
            # is gone.
            $point = Get-CharMapPoint
            if ($null -eq $point) { Send-SceneKey $Numbers[$to]; $missed++; Start-Sleep -Milliseconds 200; continue }
            try { [void](Open-ContextMenu $point.X $point.Y) } catch { Send-SceneKey $Numbers[$to]; $missed++; continue }
            $row = Get-MenuRows | Where-Object { $_.Current.Name -match '^(Pin to|Unpin from) dock$' } | Select-Object -First 1
            if ($null -eq $row) { Send-SceneKey $Numbers[$to]; $missed++; continue }
            $r = $row.Current.BoundingRectangle
            Move-Pointer ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2))
            Start-Sleep -Milliseconds 100
            # The switch before is long done, with a menu opened since.
            $elsewhere += @(if ($null -ne $from) { & $check })
            $seen = Get-LogLength
            $from = $names[($i - 1) % $names.Count]
            # Before the key and after it, by turns.
            if ($i % 2) { Send-SceneKey $Numbers[$to] }
            Send-Click ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2))
            if (-not ($i % 2)) { Send-SceneKey $Numbers[$to] }
        }
        Start-Sleep -Seconds 2
        $elsewhere += @(& $check)
        $log = Read-LogSince $at
        $pins = [regex]::Matches($log, 'apps: (un)?pinned an app').Count
        $switches = [regex]::Matches($log, 'scenes: switched').Count
        Write-Host "  $switches switches, $pins pins made or taken off, $missed without the menu"
        Assert ($switches -ge 45) "50 keys should switch, $switches did"
        Assert ($pins -ge 20) "pins should be made as the Scenes change, only $pins were"
        Assert ($elsewhere.Count -eq 0) "a pin should be made in the Scene its menu was opened in: $($elsewhere -join '; ')"
        Assert-Marks 'after 50 switches'
        # What the dock shows is what is saved.
        Switch-Scene 0 $null
        Assert-Marks 'back on the Desktop'
    } finally { Stop-Process -Id $charmap.Id -Force -ErrorAction SilentlyContinue }
    Stop-Dock $script:Dock $run.Process
}

Record 'End task in the middle of fast switches: everything is as it was at the start' {
    foreach ($endAfterMs in 5, 40, 130) {
        [KaleoCi.Quiet]::Set($Off)
        Set-Marks
        $settings = Read-Settings
        $settings.widgets.items = @([pscustomobject]@{ id = 1; kind = 'stickyNote'; size = 'M'; x = 24; y = 24 })
        Set-Content -Path $SettingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
        $run = Start-SceneDock
        $before = Get-Look
        foreach ($number in 5, 1, 0, 3, 6, 5, 1, 3, 5) { Send-SceneKey $number; Start-Sleep -Milliseconds 20 }
        Send-SceneKey 6
        Start-Sleep -Milliseconds $endAfterMs
        Stop-Process -Id $run.Process.Id -Force
        Wait-Until -TimeoutMs 15000 -What 'the taskbar' -Condition { Test-TaskbarVisible } | Out-Null
        # Two answers of Windows, one after the other: a call that was under
        # way as the dock ended is let finish, then the put-back asks. On
        # GitHub's machine each can take 121 s, so one wait of 150 s was too
        # short for both (KD-312).
        Wait-Profile $Off "put back, ended $endAfterMs ms after a key" (2 * $QuietWaitMs)
        Assert ($null -ne (Read-Settings)) 'settings.json should be whole'
        Write-Host "  ended with $(if ($null -eq (Read-Settings).scenes.on) { 'the Desktop' } else { (Read-Settings).scenes.on }) on"
        Assert-Marks 'after End task'
        $run = Start-SceneDock
        if ($null -ne (Read-Settings).scenes.on) { Switch-Scene 0 $null }
        Assert ((Get-Look) -eq $before) "the Desktop should be as it was: $before, now $(Get-Look)"
        Wait-Profile $Off 'as it was at the start'
        Stop-Dock $script:Dock $run.Process
        Assert (Test-TaskbarVisible) 'the taskbar should be back'
    }
}

Record "A switch that can't be saved isn't made, and Alt+0 still works after it" {
    [KaleoCi.Quiet]::Set($Off)
    $run = Start-SceneDock
    Switch-Scene 1 'focus'
    $look = Get-Look
    $at = Get-LogLength
    # Held open like this, the file can be read but not replaced.
    $held = [IO.File]::Open($SettingsFile, 'Open', 'Read', 'Read')
    try {
        Send-SceneKey 0
        Wait-Until -TimeoutMs 10000 -What 'the switch refused' -Condition { (Read-LogSince $at) -match "scenes: not switched, it couldn't be saved" } | Out-Null
        Start-Sleep -Milliseconds 700
        Save-Screen 'not-saved'
    } finally { $held.Dispose() }
    Assert ((Read-Settings).scenes.on -eq 'focus') 'the file should still have Focus on'
    Assert ((Get-Look) -eq $look) 'nothing in the file should have changed'
    Assert ((Read-LogSince $at) -notmatch 'scenes: switched') 'nothing should be shown that is not saved'
    Switch-Scene 0 $null
    Assert ((Read-LogSince $at) -match 'scenes: switched') 'Alt+0 should work once the file can be written'
    Stop-Dock $script:Dock $run.Process
}

Record "Settings that can't be read at the start: said once, nothing written over, and all back at the next start" {
    [KaleoCi.Quiet]::Set($Off)
    $run = Start-SceneDock
    $look = Get-Look
    Stop-Dock $script:Dock $run.Process
    $hash = (Get-FileHash $SettingsFile).Hash
    $at = Get-LogLength
    # Held like this, no other program can open it, as while a backup runs.
    $held = [IO.File]::Open($SettingsFile, 'Open', 'Read', 'None')
    try {
        $run = Start-Dock $script:Dock
        Wait-Until -TimeoutMs 20000 -What 'the toast' -Condition { (Read-LogSince $at) -match "the user was told that they couldn't be read" } | Out-Null
        Start-Sleep -Milliseconds 700
        Save-Screen 'not-read'
    } finally { $held.Dispose() }
    # Free again, and a change is still not saved over it.
    Send-SceneKey 1
    Start-Sleep -Seconds 3
    Stop-Dock $script:Dock $run.Process
    Assert ((Get-FileHash $SettingsFile).Hash -eq $hash) 'settings.json should be as it was'
    $told = [regex]::Matches((Read-LogSince $at), "the user was told that they couldn't be read").Count
    Assert ($told -eq 1) "it should be said once, not $told times"
    Assert ((Read-LogSince $at) -notmatch 'scenes: switched') 'nothing should be switched in a run that keeps nothing'
    $run = Start-SceneDock
    Assert ((Get-Look) -eq $look) 'pins and widgets should be back'
    Stop-Dock $script:Dock $run.Process
}

# Leaves the Desktop on and one Scene with a rule of its own.
function Set-When([string]$Scene, $When) {
    $settings = Read-Settings
    $settings.scenes = [pscustomobject]@{ on = $null; keys = $true; games = $true; scenes = @{ $Scene = @{ quiet = $false; when = $When } } }
    Set-Content -Path $SettingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
}

function Wait-Scene($Expected, [int]$TimeoutMs, [string]$What) {
    Wait-Until -TimeoutMs $TimeoutMs -What $What -Condition {
        $now = Read-Settings
        $null -ne $now -and $now.scenes.on -eq $Expected
    } | Out-Null
}

$chosen = Join-Path $env:WINDIR 'System32\charmap.exe'
$app = @{ kind = 'app'; key = "path:$($chosen.ToLowerInvariant())"; name = 'Character Map' }

# A film, a slide show or a program that isn't known as a game: Windows
# doesn't say which, and Kaleo doesn't guess.
Record 'A full-screen window that is no known game turns no Scene on (KD-211)' {
    $settings = Read-Settings
    $settings.scenes = [pscustomobject]@{ on = $null; keys = $true; games = $true; scenes = @{} }
    Set-Content -Path $SettingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    $run = Start-SceneDock
    $at = Get-LogLength
    $full = Start-FullWindow
    try {
        Wait-Until -TimeoutMs 10000 -What 'the dock to step aside' -Condition { (Read-LogSince $at) -match 'a full-screen app opened or closed.*open=true' } | Out-Null
        Start-Sleep -Seconds 5
        Assert (Test-FullWindowInFront $full) 'the full-screen window lost the screen: nothing was judged'
        Assert ($null -eq (Read-Settings).scenes.on) "no Scene should turn on, $((Read-Settings).scenes.on) did"
    } finally { Stop-FullWindow $full }
    Stop-Dock $script:Dock $run.Process
}

Record 'An app brings its Scene, and closing it brings the Desktop back' {
    Set-When 'code' $app
    $run = Start-SceneDock
    Assert ($null -eq (Read-Settings).scenes.on) 'no Scene before the app is open'
    $opened = Start-Process $chosen -PassThru
    Wait-Scene 'code' 15000 'Code with its app'
    Stop-Process -Id $opened.Id -Force
    Wait-Scene $null 15000 'the Desktop after it'
    # It went by itself, so for the same app it waits a minute (KD-117).
    $gone = [Diagnostics.Stopwatch]::StartNew()
    $opened = Start-Process $chosen -PassThru
    Wait-Scene 'code' 90000 'Code with its app again'
    Write-Host "  back after $([int]$gone.Elapsed.TotalSeconds) s"
    Assert ($gone.Elapsed.TotalSeconds -ge 55) "Code should stay off for a minute, it was back after $($gone.Elapsed.TotalSeconds) s"
    # Left by hand while the app is open: it stays left.
    Switch-Scene 0 $null
    Start-Sleep -Seconds 5
    Assert ($null -eq (Read-Settings).scenes.on) 'a switch by hand should win while the app stays open'
    # Also over a restart with the app still open (KD-109), and no longer
    # than that: closed and opened again, it brings its Scene.
    $down = @((Read-Settings).scenes.turnedDown)
    Assert ($down.Count -eq 1 -and $down[0].scene -eq 'code' -and $down[0].reason.key -eq $app.key) 'what was turned down should be saved with its app'
    Stop-Dock $script:Dock $run.Process
    $run = Start-SceneDock
    Start-Sleep -Seconds 6
    Assert ($null -eq (Read-Settings).scenes.on) 'a switch by hand should win over a restart too'
    Stop-Process -Id $opened.Id -Force
    Wait-Until -TimeoutMs 15000 -What 'what was turned down to be over' -Condition { $null -eq (Read-Settings).scenes.turnedDown } | Out-Null
    $opened = Start-Process $chosen -PassThru
    Wait-Scene 'code' 15000 'Code with its app opened again after the restart'
    Stop-Process -Id $opened.Id -Force
    Stop-Dock $script:Dock $run.Process
}

Record "An app pinned on the Desktop but not in its Scene: the Scene comes once and stays (KD-117)" {
    # The pin has an ID that Character Map's window doesn't show, as many
    # programs' pins do.
    $settings = Read-Settings
    $pin = New-Pin 'charmap'
    $pin.identity = @{ aumid = 'Kaleo.Ci.CharMap'; exe = $chosen }
    $settings.apps.pinned = @($pin)
    $settings.scenes = [pscustomobject]@{ on = $null; keys = $true; games = $true; scenes = @{
            code = @{ quiet = $false; when = @{ kind = 'app'; key = 'aumid:kaleo.ci.charmap'; name = 'Character Map' }
                set = @{ pinned = @(New-Pin 'winver'); widgets = @{ items = @(); dock = @() } } } } }
    Set-Content -Path $SettingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    $run = Start-SceneDock
    $at = Get-LogLength
    $opened = Start-Process $chosen -PassThru
    try {
        Wait-Scene 'code' 15000 'Code with its app'
        Start-Sleep -Seconds 15
        $switches = [regex]::Matches((Read-LogSince $at), 'scenes: switched').Count
        Assert ($switches -eq 1) "Code should come once and stay, there were $switches switches"
        Assert ((Read-Settings).scenes.on -eq 'code') 'Code should still be on'
        # Left by hand it stays left, in the place that has the pin.
        Switch-Scene 0 $null
        Start-Sleep -Seconds 6
        Assert ($null -eq (Read-Settings).scenes.on) 'a switch by hand should win while the app stays open'
    } finally { Stop-Process -Id $opened.Id -Force -ErrorAction SilentlyContinue }
    Stop-Dock $script:Dock $run.Process
}

Record 'Of two apps the one opened last has its Scene, also after a restart (KD-118)' {
    # Create is the later one in the list of Scenes, Code the later opened.
    $other = Join-Path $env:WINDIR 'System32\notepad.exe'
    $settings = Read-Settings
    $settings.scenes = [pscustomobject]@{ on = $null; keys = $true; games = $true; scenes = @{
            create = @{ quiet = $false; when = @{ kind = 'app'; key = "path:$($other.ToLowerInvariant())"; name = 'Notepad' } }
            code = @{ quiet = $false; when = $app } } }
    Set-Content -Path $SettingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    $run = Start-SceneDock
    $opened = @(Start-Process $other -PassThru)
    try {
        Wait-Scene 'create' 15000 'Create with the first app'
        $opened += Start-Process $chosen -PassThru
        Wait-Scene 'code' 15000 'Code with the second app'
        Stop-Dock $script:Dock $run.Process
        $run = Start-SceneDock
        Start-Sleep -Seconds 6
        Assert ((Read-Settings).scenes.on -eq 'code') "Code should still be on after a restart, it is $((Read-Settings).scenes.on)"
        Stop-Process -Id $opened[1].Id -Force
        Wait-Scene 'create' 15000 'Create once the second app is closed'
    } finally { $opened | Stop-Process -Force -ErrorAction SilentlyContinue }
    Stop-Dock $script:Dock $run.Process
}

Record 'A time brings its Scene and takes it away' {
    $minute = [int][math]::Floor([datetime]::Now.TimeOfDay.TotalMinutes)
    Set-When 'chill' @{ kind = 'time'; from = ($minute + 2) % 1440; to = ($minute + 4) % 1440 }
    $run = Start-SceneDock
    Assert ($null -eq (Read-Settings).scenes.on) 'no Scene before its time'
    # It comes while a game has the screen (KD-211): under it, with nothing
    # of Kaleo's over it and the keyboard still the game's.
    $full = Start-FullWindow
    try {
        $game = [KaleoCi.Native]::GetForegroundWindow()
        Wait-Scene 'chill' 240000 'Chill at its time'
        $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
        $spots = @{ 'the middle' = @(($w / 2), ($h / 2)); 'the dock''s place' = @(($w / 2), ($h - 30)); 'the Island''s place' = @(($w / 2), 20); 'a toast''s place' = @(($w - 120), ($h - 130)) }
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ($clock.ElapsedMilliseconds -lt 4000) {
            foreach ($spot in $spots.GetEnumerator()) {
                $there = Get-WindowAtPoint ([int]$spot.Value[0]) ([int]$spot.Value[1])
                Assert ($there -eq $game) "at $($spot.Key) there should be the full-screen window, not $there"
            }
            foreach ($title in 'Kaleo Dock toast', 'Kaleo Dock Island') {
                $ours = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
                Assert ($ours -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($ours)) "$title should not show over a game"
            }
            Start-Sleep -Milliseconds 100
        }
        Assert (Test-FullWindowInFront $full) 'the full-screen window should keep the keyboard'
    } finally { Stop-FullWindow $full }
    Wait-Scene $null 240000 'the Desktop after it'
    Stop-Dock $script:Dock $run.Process
}

# A game: a program of its own with the whole screen, and as Windows lists
# the games it has seen for its Game Bar.
$GameExe = Join-Path $env:LOCALAPPDATA 'KaleoCiGame\kaleo-ci-game.exe'
$GameKey = 'HKCU:\System\GameConfigStore\Children\kaleo-ci-game'
function New-Game {
    New-Item -ItemType Directory -Force -Path (Split-Path $GameExe) | Out-Null
    & (Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe') /nologo /target:winexe "/out:$GameExe" /r:System.Windows.Forms.dll /r:System.Drawing.dll (Join-Path $PSScriptRoot 'FullGame.cs') | Out-Host
    Assert (Test-Path $GameExe) 'the game for this test was not built'
    New-Item -Path $GameKey -Force | Out-Null
    Set-ItemProperty -Path $GameKey -Name 'MatchedExeFullPath' -Value $GameExe
}
function Start-Game {
    $game = Start-Process $GameExe -PassThru
    $null = $game.Handle
    try { Wait-Until -TimeoutMs 30000 -What 'the game in front' -Condition { Test-FullWindowInFront $game } | Out-Null } catch { Stop-FullWindow $game; throw }
    return $game
}
function Start-WithGames {
    $settings = Read-Settings
    $settings.scenes = [pscustomobject]@{ on = $null; keys = $true; games = $true; scenes = @{} }
    Set-Content -Path $SettingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    Move-Pointer 5 5
    return Start-SceneDock
}
function Wait-ToastWords([string[]]$Words) {
    Wait-Until -TimeoutMs 30000 -What 'the toast' -Condition { (Get-Toast) -ne [IntPtr]::Zero } | Out-Null
    $script:names = @()
    try {
        Wait-Until -TimeoutMs 5000 -What 'its words' -Condition {
            $script:names = @(Get-ToastNames | ForEach-Object { $_.Current.Name })
            -not ($Words | Where-Object { $_ -notin $script:names })
        } | Out-Null
    } catch { throw "the toast should say $($Words -join ' / '), it says $($script:names -join ' / ')" }
}

Record 'The first Scene a game brings says why, once the game leaves the screen, and goes back (KD-292)' {
    New-Game
    $run = Start-WithGames
    $at = Get-LogLength
    $game = Start-Game
    try {
        Wait-Scene 'game' 15000 'Game with the game'
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ($clock.ElapsedMilliseconds -lt 8000) {
            Assert (Test-FullWindowInFront $game) 'the game lost the screen: nothing was judged'
            Assert ((Get-Toast) -eq [IntPtr]::Zero) 'no toast should show over the game'
            Start-Sleep -Milliseconds 200
        }
        Assert ($null -eq (Read-Settings).scenes.gameHint) 'it should not count as said before it is'
        # What Alt+Tab does to it.
        [KaleoCi.Native]::ShowWindow([KaleoCi.Native]::GetForegroundWindow(), 6) | Out-Null
        Wait-ToastWords 'Game turned on by itself', 'It does that with a full-screen game. Alt+0 goes back to your desktop.', 'Go back', 'Not for games'
        Save-Screen 'first-by-itself'
        Send-ToastClick 'Go back'
        Wait-Scene $null 10000 'the Desktop, by Go back'
        $now = Read-Settings
        Assert ($now.scenes.games -eq $true) 'Go back should leave the switch for games on'
        Assert ($now.scenes.gameHint -eq $true) 'that it was said should be saved'
        # Still running, and left by hand: it stays left.
        Start-Sleep -Seconds 4
        Assert ($null -eq (Read-Settings).scenes.on) 'Game should stay off after Go back'
    } finally { Stop-FullWindow $game }
    # The second time it comes and says nothing.
    Move-Pointer 5 5
    Start-Sleep -Seconds 4
    $game = Start-Game
    try { Wait-Scene 'game' 90000 'Game with the game again' } finally { Stop-FullWindow $game }
    Wait-Scene $null 15000 'the Desktop after it'
    Start-Sleep -Seconds 6
    Assert ((Get-ToastsSince $at) -eq 1) "one toast in all, there were $(Get-ToastsSince $at)"
    Stop-Dock $script:Dock $run.Process
}

Record 'Said only after the game is closed, it turns Game off for games (KD-292)' {
    $run = Start-WithGames
    $game = Start-Game
    try { Wait-Scene 'game' 15000 'Game with the game' } finally { Stop-FullWindow $game }
    Wait-ToastWords 'Game was on while you played', 'It turns on by itself with a full-screen game.', 'Not for games'
    Assert ($script:names -notcontains 'Go back') 'there is nothing to go back from'
    Assert ($null -eq (Read-Settings).scenes.on) 'the Desktop should be back with the game closed'
    Send-ToastClick 'Not for games'
    Wait-Until -TimeoutMs 10000 -What 'the switch for games off' -Condition { $now = Read-Settings; $null -ne $now -and $now.scenes.games -eq $false } | Out-Null
    Move-Pointer 5 5
    $game = Start-Game
    try {
        Start-Sleep -Seconds 6
        Assert (Test-FullWindowInFront $game) 'the game lost the screen: nothing was judged'
        Assert ($null -eq (Read-Settings).scenes.on) 'a game should turn nothing on any more'
    } finally { Stop-FullWindow $game }
    Stop-Dock $script:Dock $run.Process
}
Remove-Item -Path $GameKey -Recurse -Force -ErrorAction SilentlyContinue

Record 'The first Scene an app brings says why, and Not by itself takes its app away (KD-292)' {
    Set-When 'code' $app
    Move-Pointer 5 5
    $run = Start-SceneDock
    $opened = Start-Process $chosen -PassThru
    try {
        Wait-Scene 'code' 15000 'Code with its app'
        Wait-ToastWords 'Code turned on by itself', 'The app you chose for it is open. Alt+0 goes back to your desktop.', 'Go back', 'Not by itself'
        Send-ToastClick 'Not by itself'
        Wait-Until -TimeoutMs 10000 -What 'the Desktop, and Code without its app' -Condition { $now = Read-Settings; $null -ne $now -and $null -eq $now.scenes.on -and $null -eq $now.scenes.scenes.code.when } | Out-Null
        Assert ($null -eq (Read-Settings).scenes.gameHint) 'games are not told of with it'
    } finally { Stop-Process -Id $opened.Id -Force -ErrorAction SilentlyContinue }
    Stop-Dock $script:Dock $run.Process
}

[KaleoCi.Quiet]::Set($userProfile)
$results | Format-Table -AutoSize -Wrap | Out-String | Write-Host
if ($env:GITHUB_STEP_SUMMARY) {
    $rows = $results | ForEach-Object { "| $($_.Test) | $($_.Result) | $($_.Detail) |" }
    (@('### Scenes', '', '| Test | Result | Detail |', '| --- | --- | --- |') + $rows) -join "`n" | Out-File -FilePath $env:GITHUB_STEP_SUMMARY -Append -Encoding utf8
}
if ($results | Where-Object Result -ne 'pass') { exit 1 }
