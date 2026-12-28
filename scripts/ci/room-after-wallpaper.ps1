# The room the dock keeps free for itself (its AppBar band, 70 px for a
# medium dock at 100%) stays when the wallpaper changes while the dock runs:
# a window that fills the screen may not end under the dock. Seen in the
# pictures of run 52207797510 (windows-2022, Windows 10's kind of shell): a
# window made to fill Windows' work area ended at y 1040, the taskbar's
# 40 px, not at 1010, in the parts that change the wallpaper meanwhile. The
# wallpaper is the guess, so every case is one thing alone: nothing at all,
# only the broadcast, the picture as the old call sets it, as Windows'
# Settings and a Scene set it, a plain colour, light to dark, Kaleo's own
# Scene, and a picture set right before the dock starts.
#
# Each case starts its own dock and reads Windows' work area every 100 ms.
# Red: the room is not the dock's $SettleSeconds after the change. A dip that
# comes back by itself is printed and no red. A case whose dock has no room
# of its own before the change says NOT JUDGED, which fails too. The
# taskbar has to be back after every quit.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir,
    [int]$SettleSeconds = 10
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Walls.cs')
Add-Type -Namespace KaleoCi -Name RoomKeys -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
[System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint action, uint param, string value, uint flags);
[System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] public static extern System.IntPtr SendMessageTimeoutW(System.IntPtr hwnd, uint msg, System.UIntPtr w, string l, uint flags, uint ms, out System.UIntPtr result);
'@
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$screen = [KaleoCi.Native]::GetSystemMetrics(1)
$desktopKey = 'HKCU:\Control Panel\Desktop'
$personalize = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$wasWallpaper = (Get-ItemProperty -Path $desktopKey -Name WallPaper -ErrorAction SilentlyContinue).WallPaper
$wasLight = Get-ItemProperty -Path $personalize -ErrorAction SilentlyContinue
$settingsFile = Join-Path $script:DataDir 'settings.json'

function New-Picture([string]$Name, [string]$Colour) {
    $path = Join-Path $OutDir "$Name.bmp"
    $bitmap = New-Object Drawing.Bitmap 640, 360
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.Clear([Drawing.ColorTranslator]::FromHtml($Colour))
    $g.Dispose()
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Bmp)
    $bitmap.Dispose()
    return $path
}
$one = New-Picture 'one' '#3A5A40'
$two = New-Picture 'two' '#C9B79C'

function Set-ByOldCall([string]$Path) { [void][KaleoCi.RoomKeys]::SystemParametersInfoW(0x0014, 0, $Path, 3) }
function Set-LightApps([bool]$On) {
    foreach ($name in 'AppsUseLightTheme', 'SystemUsesLightTheme') { Set-ItemProperty -Path $personalize -Name $name -Value ([int]$On) -Type DWord }
}
function Send-SettingChange([string]$What) {
    $result = [UIntPtr]::Zero
    [void][KaleoCi.RoomKeys]::SendMessageTimeoutW([IntPtr]0xFFFF, 0x001A, [UIntPtr]::Zero, $What, 2, 5000, [ref]$result)
}
function Send-SceneKey([int]$Number) {
    $key = [byte](0x30 + $Number)
    [KaleoCi.RoomKeys]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.RoomKeys]::keybd_event($key, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 30
    [KaleoCi.RoomKeys]::keybd_event($key, 0, 2, [UIntPtr]::Zero)
    [KaleoCi.RoomKeys]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
}

function Get-Room { $screen - (Get-WorkArea).Bottom }

# The room every 100 ms for $Seconds, as "ms:room" for each change of it.
function Watch-Room([double]$Seconds) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $seen = [System.Collections.Generic.List[string]]::new()
    $last = $null
    while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
        $room = Get-Room
        if ($room -ne $last) { $seen.Add("$($clock.ElapsedMilliseconds) ms: $room px"); $last = $room }
        Start-Sleep -Milliseconds 100
    }
    return $seen
}

function Write-Picture([string]$Name) {
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $bitmap = Get-ScreenBitmap 0 ($screen - 160) $width 160
    $file = Join-Path $OutDir "$Name.png"
    $bitmap.Save($file, [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($file))
    $count = [Math]::Ceiling($data.Length / 12000)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT $Name $($i + 1)/$count $($data.Substring($i * 12000, [Math]::Min(12000, $data.Length - $i * 12000)))"
    }
}

$rows = [System.Collections.Generic.List[object]]::new()
$run = $null
$window = $null

# One case: a new dock, its room, $Do, and the room after it. $Before runs
# right before the dock starts.
function Test-Room([string]$Name, [scriptblock]$Do, [scriptblock]$Before) {
    Write-Host "== $Name"
    $result = 'pass'; $why = ''
    $script:nothing = ''
    Set-ByOldCall $one
    Start-Sleep -Seconds 3
    try {
        if ($Before) { & $Before }
        $script:run = Start-Dock $dock
        # The dock takes its room once the taskbar is hidden.
        $start = Watch-Room 6
        $glass = Get-DockGlassRect
        $dockRoom = if ($glass) { $screen - $glass.Top } else { 0 }
        $room = Get-Room
        Write-Host "  start: $($start -join ', '); the glass begins $dockRoom px from the screen's edge"
        $after = @()
        if (-not $Before -and ($dockRoom -le 0 -or $room -lt $dockRoom)) {
            $result = 'NOT JUDGED'; $why = "the room was $room px before the change, the dock's is $dockRoom px"
        } else {
            $changed = Get-LogLength
            & $Do
            $after = Watch-Room $SettleSeconds
            $room = Get-Room
            Write-Host "  after: $($after -join ', ')"
            (Read-LogSince $changed) -split "`n" | Where-Object { $_ -match 'work area|dock band|dock placed|scenes: switched|wallpaper' } | Select-Object -First 12 | ForEach-Object { Write-Host "    $($_.Trim())" }
            # What a window that fills the screen gets, as the pictures had it.
            $script:window = Start-Backdrop '#F2F0EA'
            $frame = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
            $glass = Get-DockGlassRect
            $dockRoom = if ($glass) { $screen - $glass.Top } else { 0 }
            $under = $frame.Bottom - ($screen - $dockRoom)
            Write-Host "  a window that fills the work area ends at $($frame.Bottom), the glass begins at $($screen - $dockRoom)"
            # The Scenes' own pictures stay out of the log.
            if ($Name -notmatch 'Scene') { Write-Picture "room-$($Name -replace '[^A-Za-z0-9]+', '-')" }
            if ($dockRoom -le 0) { $result = 'NOT JUDGED'; $why = "the dock's glass was not found after it" }
            elseif ($room -lt $dockRoom -or $under -gt 0) { $result = 'FAIL'; $why = "the room is $room px, the dock's is $dockRoom px: a window ends $under px under the dock" }
            elseif ($script:nothing) { $result = 'NOT JUDGED'; $why = $script:nothing }
            elseif (@($after).Count -gt 1) { $why = "it changed and came back: $($after -join ', ')" }
        }
        if (Test-TaskbarVisible) { $result = 'FAIL'; $why = "the taskbar is on screen; $why" }
    } catch { $result = 'FAIL'; $why = "$_" }
    finally {
        if ($script:window -and -not $script:window.HasExited) { $script:window | Stop-Process -Force -ErrorAction SilentlyContinue }
        $script:window = $null
    }
    # Quit gives the taskbar back, and its own room.
    try {
        if ($script:run) { Stop-Dock $dock $script:run.Process }
        $script:run = $null
        Wait-Until -TimeoutMs 10000 -What 'the taskbar on screen after Quit' -Condition { Test-TaskbarVisible } | Out-Null
    } catch { $result = 'FAIL'; $why = "$why; after it: $_" }
    $rows.Add([pscustomobject]@{ Case = $Name; Result = $result; Why = $why })
    Write-Host "$(if ($result -eq 'pass') { 'PASS' } else { "::error::$result" }) $Name$(if ($why) { ": $why" })"
}

$env:KALEO_LOG = 'debug'
try {
    powercfg /change monitor-timeout-ac 0
    $dock = Install-Dock $Installer
    $first = Start-Dock $dock
    Wait-Until -What 'settings.json' -Condition { Test-Path $settingsFile } | Out-Null
    Stop-Dock $dock $first.Process
    # The case is a dock that keeps its room, the one a new user gets.
    $settings = Get-Content $settingsFile -Raw | ConvertFrom-Json
    Write-Host "Screen $screen px high, dock size $($settings.dock.size), hide $($settings.dock.hide); without the dock the room is $(Get-Room) px"

    Test-Room 'nothing changes' { }
    Test-Room 'only the broadcast' { Send-SettingChange 'ImmersiveColorSet' }
    Test-Room 'light to dark apps' { Set-LightApps $false; Send-SettingChange 'ImmersiveColorSet' }
    Set-LightApps $true
    Test-Room 'a picture, the old call' { Set-ByOldCall $two }
    Test-Room 'a picture, as Settings sets it' { [KaleoCi.Walls]::Set($two, 4) }
    Test-Room 'a plain colour' { Set-ByOldCall '' }
    Test-Room 'a picture right before the start' { } { Set-ByOldCall $two }
    # Chill (Alt+4): it leaves Do Not Disturb alone. Its picture is in the
    # installer or not: what Windows shows after it is printed.
    Test-Room 'Kaleo''s own Scene' {
        $was = [KaleoCi.Walls]::File()
        Send-SceneKey 4
        Wait-Until -TimeoutMs 10000 -What 'Chill is on' -Condition { (Get-Content $settingsFile -Raw | ConvertFrom-Json).scenes.on -eq 'chill' } | Out-Null
        Start-Sleep -Seconds 3
        $now = [KaleoCi.Walls]::File()
        $hide = (Get-Content $settingsFile -Raw | ConvertFrom-Json).dock.hide
        Write-Host "  the Scene changed the wallpaper: $($now -ne $was); the dock's hide is $hide"
        if ($now -eq $was) { $script:nothing = 'the Scene changed no wallpaper' }
    }
} finally {
    if ($window -and -not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
    if ($run) { try { Stop-Dock $dock $run.Process } catch { Write-Host "  quit at the end: $_" } }
    Set-ByOldCall "$wasWallpaper"
    foreach ($name in 'AppsUseLightTheme', 'SystemUsesLightTheme') {
        if ($null -ne $wasLight.$name) { Set-ItemProperty -Path $personalize -Name $name -Value $wasLight.$name -Type DWord }
        else { Remove-ItemProperty -Path $personalize -Name $name -ErrorAction SilentlyContinue }
    }
}

$table = "### The dock's room after a new wallpaper`n`n| Case | Result | Why |`n|---|---|---|`n" + (($rows | ForEach-Object { "| $($_.Case) | $($_.Result) | $($_.Why) |" }) -join "`n") + "`n"
if ($env:GITHUB_STEP_SUMMARY) { $table | Out-File -Append $env:GITHUB_STEP_SUMMARY }
Write-Host $table
$bad = @($rows | Where-Object Result -eq 'FAIL')
$unjudged = @($rows | Where-Object Result -eq 'NOT JUDGED')
Write-Host "Room after a wallpaper: $($rows.Count - $bad.Count - $unjudged.Count) passed, $($bad.Count) failed, $($unjudged.Count) judged nothing$(if ($unjudged.Count) { " ($(($unjudged.Case) -join ', '))" })"
if ($rows.Count -lt 8) { Write-Host "::error::only $($rows.Count) of 8 cases ran"; exit 1 }
if ($bad.Count -or $unjudged.Count) { exit 1 }
exit 0
