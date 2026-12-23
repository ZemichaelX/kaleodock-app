# Scenes on a real Windows desktop, in the installed dock: the real keys
# (Alt+1 to Alt+7, Alt+0) switch them, each has its own widgets, Alt+0
# brings the Desktop back exactly as it was, and Do Not Disturb from a Scene
# is Kaleo's own change: put back when the Scene is left and on every way
# out, unless it was the user's (docs/decisions.md). A Scene also turns on
# by itself, with an app and at a time, and goes again. Windows' setting is
# read back through the same shell object its own button uses. Exits
# non-zero on any failure.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Add-Type -Path (Join-Path $PSScriptRoot 'Quiet.cs')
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

# Null while the file is being replaced.
function Read-Settings { try { Get-Content $SettingsFile -Raw | ConvertFrom-Json } catch { $null } }

# What is on screen, to compare: the pins and the widgets with their places.
function Get-Look { $now = Read-Settings; ConvertTo-Json @($now.apps.pinned, $now.widgets.items) -Depth 8 -Compress }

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

function Wait-Profile([string]$Wanted, [string]$What) {
    Wait-Until -TimeoutMs $QuietWaitMs -What $What -Condition { ([KaleoCi.Quiet]::Get() -eq $Off) -eq ($Wanted -eq $Off) } | Out-Null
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

Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
$script:Dock = Find-InstalledDock
$script:Watchdog = Join-Path (Split-Path $script:Dock) 'kaleo-watchdog.exe'
$userProfile = [KaleoCi.Quiet]::Get()

# The settings come with the first start; then a widget of the user's own.
$first = Start-Dock $script:Dock
Wait-Until -What 'settings.json' -Condition { $null -ne (Read-Settings) } | Out-Null
Stop-Dock $script:Dock $first.Process
$settings = Read-Settings
$settings.widgets.items = @([pscustomobject]@{ id = 1; kind = 'stickyNote'; size = 'M'; x = 24; y = 24 })
Set-Content -Path $SettingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM

Record 'Alt+1 puts the Desktop away, Alt+0 brings it back as it was' {
    [KaleoCi.Quiet]::Set($Off)
    $run = Start-SceneDock
    # The widgets sit under every app, the runner's terminal included.
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Start-Sleep -Milliseconds 1500
    $before = Get-Look
    Save-Screen 'desktop'
    foreach ($scene in @(@(1, 'focus', 'focus,nextEvent'), @(4, 'chill', 'nowPlaying,weather'), @(6, 'code', 'cpu,clock'))) {
        Switch-Scene $scene[0] $scene[1]
        $kinds = @((Read-Settings).widgets.items | ForEach-Object kind) -join ','
        Assert ($kinds -eq $scene[2]) "$($scene[1]) should start with $($scene[2]), it has $kinds"
        Start-Sleep -Milliseconds 1500
        Save-Screen $scene[1]
    }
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

Record 'An app brings its Scene, and closing it brings the Desktop back' {
    Set-When 'code' $app
    $run = Start-SceneDock
    Assert ($null -eq (Read-Settings).scenes.on) 'no Scene before the app is open'
    $opened = Start-Process $chosen -PassThru
    Wait-Scene 'code' 15000 'Code with its app'
    Stop-Process -Id $opened.Id -Force
    Wait-Scene $null 15000 'the Desktop after it'
    # Left by hand while the app is open: it stays left.
    $opened = Start-Process $chosen -PassThru
    Wait-Scene 'code' 15000 'Code with its app again'
    Switch-Scene 0 $null
    Start-Sleep -Seconds 5
    Assert ($null -eq (Read-Settings).scenes.on) 'a switch by hand should win while the app stays open'
    Stop-Process -Id $opened.Id -Force
    Stop-Dock $script:Dock $run.Process
}

Record 'A time brings its Scene and takes it away' {
    $minute = [int][math]::Floor([datetime]::Now.TimeOfDay.TotalMinutes)
    Set-When 'chill' @{ kind = 'time'; from = ($minute + 2) % 1440; to = ($minute + 4) % 1440 }
    $run = Start-SceneDock
    Assert ($null -eq (Read-Settings).scenes.on) 'no Scene before its time'
    Wait-Scene 'chill' 240000 'Chill at its time'
    Wait-Scene $null 240000 'the Desktop after it'
    Stop-Dock $script:Dock $run.Process
}

[KaleoCi.Quiet]::Set($userProfile)
$results | Format-Table -AutoSize -Wrap | Out-String | Write-Host
if ($env:GITHUB_STEP_SUMMARY) {
    $rows = $results | ForEach-Object { "| $($_.Test) | $($_.Result) | $($_.Detail) |" }
    (@('### Scenes', '', '| Test | Result | Detail |', '| --- | --- | --- |') + $rows) -join "`n" | Out-File -FilePath $env:GITHUB_STEP_SUMMARY -Append -Encoding utf8
}
if ($results | Where-Object Result -ne 'pass') { exit 1 }
