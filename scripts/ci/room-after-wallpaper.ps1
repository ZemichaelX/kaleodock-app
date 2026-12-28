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
# comes back by itself is printed and no red. Notepad is maximised before the
# change and another after it: where each ends is printed and pictured. After
# a red the script tries what gives the room back (Get-Back). A case whose
# dock has no room
# of its own before the change says NOT JUDGED, which fails too. The
# taskbar has to be back after every quit.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir,
    # Also the steps of the design job's parts whose pictures had the fault
    # (Test-DesignWay), with its test build from this folder.
    [string]$DesignWay = '',
    # Only this: what wakes an Explorer that stopped working out the room
    # (Test-Ways, KD-633). A probe: it prints, and judges nothing.
    [switch]$Ways,
    [int]$SettleSeconds = 10
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Walls.cs')
Add-Type -Namespace KaleoCi -Name RoomKeys -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
[System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint action, uint param, string value, uint flags);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool SetWindowPos(System.IntPtr hwnd, System.IntPtr after, int x, int y, int width, int height, uint flags);
[System.Runtime.InteropServices.DllImport("shell32.dll")] public static extern int SHQueryUserNotificationState(out int state);
[System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] public static extern System.IntPtr SendMessageTimeoutW(System.IntPtr hwnd, uint msg, System.UIntPtr w, string l, uint flags, uint ms, out System.UIntPtr result);
'@
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$screen = [KaleoCi.Native]::GetSystemMetrics(1)
$desktopKey = 'HKCU:\Control Panel\Desktop'
$personalize = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$wasWallpaper = (Get-ItemProperty -Path $desktopKey -Name WallPaper -ErrorAction SilentlyContinue).WallPaper
$wasLight = Get-ItemProperty -Path $personalize -ErrorAction SilentlyContinue
$settingsFile = Join-Path $script:DataDir 'settings.json'
$script:shots = 0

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

# How deep the dock is, from the screen's edge to its glass's top. The page
# answers UI Automation's first question with nothing (run 52211596730), so
# it is asked until it does.
function Get-DockRoom {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt 10000) {
        $glass = Get-DockGlassRect
        if ($glass) { return $screen - $glass.Top }
        Start-Sleep -Milliseconds 200
    }
    return 0
}

# Sends Explorer a band for the dock's own window, as the dock does. Explorer
# goes by the window, not by who asks.
function Send-Band([int]$Depth) {
    $data = New-AppBarData
    $data.hWnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    $data.uEdge = 3 # ABE_BOTTOM
    $rect = New-Object KaleoCi.Native+RECT
    $rect.Left = 0; $rect.Right = [KaleoCi.Native]::GetSystemMetrics(0); $rect.Bottom = $screen; $rect.Top = $screen - $Depth
    $data.rc = $rect
    [void][KaleoCi.Native]::SHAppBarMessage(3, [ref]$data) # ABM_SETPOS
}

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
    Write-Shot $file
}
function Write-Shot([string]$File) {
    $name = [IO.Path]::GetFileNameWithoutExtension($File)
    $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($File))
    $count = [Math]::Ceiling($data.Length / 12000)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT $name $($i + 1)/$count $($data.Substring($i * 12000, [Math]::Min(12000, $data.Length - $i * 12000)))"
    }
}

# Notepad, maximised; its process.
function Open-Maximised {
    $app = Start-Process notepad -PassThru
    Wait-Until -TimeoutMs 10000 -What 'Notepad' -Condition { $app.Refresh(); $app.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
    [void][KaleoCi.Native]::ShowWindow($app.MainWindowHandle, 3)
    Start-Sleep -Milliseconds 800
    $script:apps += $app
    return $app
}
function Get-Bottom($App) { $App.Refresh(); (Get-FrameBounds $App.MainWindowHandle).Bottom }
function Edit-Settings([scriptblock]$Edit) {
    $settings = Get-Content $settingsFile -Raw | ConvertFrom-Json
    & $Edit $settings
    Set-Content -Path $settingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
}
# What gives a lost room back, tried in turn and printed; no verdict. The
# next case's new start says whether a restart does.
function Get-Back([int]$DockRoom) {
    Write-Host "  what gives the room back: $(Get-Room) px of $DockRoom now, with a window opened and maximised since"
    Send-Band $DockRoom
    Write-Host "    the same band sent once more: $((Watch-Room 3) -join ', ')"
    Send-Band 0
    Send-Band $DockRoom
    $back = Watch-Room 3
    Write-Host "    first no band, then the same one: $($back -join ', ')"
    if ((Get-Room) -ge $DockRoom) { return }
    $size = (Get-Content $settingsFile -Raw | ConvertFrom-Json).dock.size
    foreach ($try in @{ Name = 'the clock with seconds'; Do = { param($s) $s.dock | Add-Member -NotePropertyName clockSeconds -NotePropertyValue $true -Force } },
        @{ Name = 'the dock large'; Do = { param($s) $s.dock.size = 'l' } },
        @{ Name = "the dock $size again"; Do = { param($s) $s.dock.size = $size; $s.dock.clockSeconds = $false } }) {
        Edit-Settings $try.Do
        Write-Host "    $($try.Name): $((Watch-Room 4) -join ', ')"
    }
}

$rows = [System.Collections.Generic.List[object]]::new()
$run = $null
$apps = @()

function Close-Apps {
    foreach ($app in $script:apps) { if (-not $app.HasExited) { $app | Stop-Process -Force -ErrorAction SilentlyContinue } }
    $script:apps = @()
}

# One case: a new dock, its room, $Do, and the room after it, then Quit (or
# with -Kill what End task does), after which the room is Windows' own again.
# $Before runs right before the dock starts.
function Test-Room([string]$Name, [scriptblock]$Do, [scriptblock]$Before, [switch]$Kill) {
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
        $dockRoom = Get-DockRoom
        $room = Get-Room
        Write-Host "  start: $($start -join ', '); the glass begins $dockRoom px from the screen's edge"
        $after = @()
        if (-not $Before -and ($dockRoom -le 0 -or $room -lt $dockRoom - 1)) {
            $result = 'NOT JUDGED'; $why = "the room was $room px before the change, the dock's is $dockRoom px"
        } else {
            $early = Open-Maximised
            $earlyWas = Get-Bottom $early
            $changed = Get-LogLength
            Write-Host "  $(Get-Date -Format 'HH:mm:ss.fff') changing"
            & $Do
            $after = Watch-Room $SettleSeconds
            $room = Get-Room
            Write-Host "  after: $($after -join ', ')"
            (Read-LogSince $changed) -split "`n" | Where-Object { $_ -match 'work area|dock band|dock placed|scenes: switched|wallpaper' } | Select-Object -First 14 | ForEach-Object { Write-Host "    $($_.Trim())" }
            $dockRoom = Get-DockRoom
            $top = $screen - $dockRoom
            $shot = "room-$($Name -replace '[^A-Za-z0-9]+', '-')"
            $earlyIs = Get-Bottom $early
            # The Scenes' own pictures stay out of the log.
            if ($Name -notmatch 'Scene') { Write-Picture "$shot-a-maximised-before" }
            $lateIs = Get-Bottom (Open-Maximised)
            if ($Name -notmatch 'Scene') { Write-Picture "$shot-b-maximised-after" }
            Write-Host "  the dock's glass begins at $top; Notepad maximised before the change ended at $earlyWas and ends at $earlyIs, one maximised after it at $lateIs"
            $under = [math]::Max($earlyIs, $lateIs) - $top
            if ($dockRoom -le 0) { $result = 'NOT JUDGED'; $why = "the dock's glass was not found after it" }
            elseif ($room -lt $dockRoom - 1 -or $under -gt 1) { $result = 'FAIL'; $why = "the room is $room px, the dock's is $dockRoom px: a window ends $under px under the dock"; Get-Back $dockRoom }
            elseif ($script:nothing) { $result = 'NOT JUDGED'; $why = $script:nothing }
            elseif (@($after).Count -gt 1) { $why = "it changed and came back: $($after -join ', ')" }
        }
        if (Test-TaskbarVisible) { $result = 'FAIL'; $why = "the taskbar is on screen; $why" }
    } catch { $result = 'FAIL'; $why = "$_" }
    # Gives the taskbar back, and its own room, also to a window that stays
    # maximised over it.
    $how = if ($Kill) { 'End task' } else { 'Quit' }
    try {
        $stays = if ($script:apps.Count) { $script:apps[0] } else { Open-Maximised }
        if ($script:run) {
            if ($Kill) { Stop-Process -Id $script:run.Process.Id -Force } else { Stop-Dock $dock $script:run.Process }
        }
        $script:run = $null
        Wait-Until -TimeoutMs 10000 -What "the taskbar on screen after $how" -Condition { Test-TaskbarVisible } | Out-Null
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while (((Get-Room) -ne $free -or [math]::Abs((Get-Bottom $stays) - ($screen - $free)) -gt 1) -and $clock.ElapsedMilliseconds -lt 10000) { Start-Sleep -Milliseconds 100 }
        $left = Get-Room
        $ends = Get-Bottom $stays
        Write-Host "  after ${how}: $left px after $($clock.ElapsedMilliseconds) ms, $free px before the dock's first start; the maximised window ends at $ends"
        if ($left -ne $free -or [math]::Abs($ends - ($screen - $free)) -gt 1) { throw "the room is $left px and the window ends at $ends, not $free px and $($screen - $free)" }
    } catch { $result = 'FAIL'; $why = "$(if ($why) { "$why; " })after ${how}: $_" }
    finally { Close-Apps }
    $rows.Add([pscustomobject]@{ Case = $Name; Result = $result; Why = $why })
    Write-Host "$(if ($result -eq 'pass') { 'PASS' } else { "::error::$result" }) $Name$(if ($why) { ": $why" })"
}

# The design job's own way, step by step: no pause between one dock's end and
# the next one's start, its screen size, its test build, its backdrop for a
# window. The room after every step; the first one without it is named.
# The dock's depth by its own last word: UI Automation's rectangle of the glass
# is wrong for seconds after a change of scale (run 52214821075).
function Get-Reserved([int]$Since) {
    $all = [regex]::Matches((Read-LogSince $Since), 'dock placed .*reserved=(\d+)')
    if ($all.Count) { [int]$all[$all.Count - 1].Groups[1].Value } else { 0 }
}
# The screen's lowest 300 px as a picture, printed too (KALEO_SHOT).
function Save-Bottom([string]$Name) {
    $bitmap = Get-ScreenBitmap 0 ($screen - 300) ([KaleoCi.Native]::GetSystemMetrics(0)) 300
    $script:shots++
    $file = '{0:00}-{1}' -f $script:shots, ($Name.ToLowerInvariant() -replace '[^a-z0-9]+', '-').Trim('-')
    $path = Join-Path $OutDir "$file.png"
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Png)
    Write-Shot $path
    return $bitmap
}
# The dock's top as drawn: over this check's flat wallpaper, with the open
# windows minimised, the first row where most of the screen's middle isn't the
# wallpaper's colour beside the dock. 0 if nothing is drawn there.
function Get-DrawnTop([string]$Name) {
    foreach ($app in $script:apps) { [void][KaleoCi.Native]::ShowWindow($app.MainWindowHandle, 6) }
    Start-Sleep -Milliseconds 1200
    $bitmap = Save-Bottom "$Name alone"
    $top = 0
    try {
        $columns = 0..95 | ForEach-Object { [int]($bitmap.Width * (0.1 + 0.8 * $_ / 95)) }
        for ($y = 0; $y -lt 300 -and -not $top; $y++) {
            $wall = $bitmap.GetPixel(4, $y)
            $drawn = 0
            foreach ($x in $columns) { if ((Get-ColourDistance $bitmap.GetPixel($x, $y) $wall) -gt 6) { $drawn++ } }
            if ($drawn -gt 48) { $top = $screen - 300 + $y }
        }
    } finally { $bitmap.Dispose() }
    foreach ($app in $script:apps) { [void][KaleoCi.Native]::ShowWindow($app.MainWindowHandle, 3) }
    Start-Sleep -Milliseconds 800
    return $top
}
function Test-Steps([string]$Name, [object[]]$Steps) {
    Write-Host "== $Name"
    $lost = @(); $why = ''; $offset = Get-LogLength
    $script:holds = $false; $script:backdrop = $null
    try {
        foreach ($step in $Steps) {
            & $step.Do
            $seen = Watch-Room 3
            $line = "  $(Get-Date -Format 'HH:mm:ss.fff') $($step.Name): $($seen -join ', ')"
            if ($step.Name -match 'window') {
                $hwnd = if ($script:backdrop) { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop') } else { $script:apps[0].MainWindowHandle }
                $line += "; the window ends at $((Get-FrameBounds $hwnd).Bottom), the dock begins at $($screen - (Get-Reserved $offset))"
            }
            Write-Host $line
            if ($step.Drawn) {
                (Save-Bottom $step.Name).Dispose()
                $drawn = Get-DrawnTop $step.Name
                $frame = Get-DockWindowRect
                $placed = $screen - (Get-Reserved $offset)
                Write-Host "    the dock is drawn from $drawn, should be $placed; its window $($frame.Top) to $($frame.Bottom); UI Automation says $($screen - (Get-DockRoom))"
                if (-not $drawn) { $script:nothing = "no dock found in the picture at '$($step.Name)'" }
                # Its soft shadow reaches a little above it.
                elseif ($drawn -lt $placed - 24 -or $drawn -gt $placed + 2) { $lost += "$($step.Name) (drawn from $drawn, not $placed)" }
            }
            if ($script:holds) {
                $need = Get-Reserved $offset
                if ($need -le 0) { $script:nothing = "the log has no place of the dock at '$($step.Name)'" }
                elseif ((Get-Room) -lt $need - 1) {
                    $lost += "$($step.Name) ($(Get-Room) of $need px)"
                    (Save-Bottom "red $Name $($step.Name)").Dispose()
                }
            }
        }
        if ($lost.Count) {
            $why = "not as it should be: $($lost -join '; ')"
            (Read-LogSince $offset) -split "`n" | Where-Object { $_ -match 'dock band|dock: |dock placed|registered|watchdog|taskbar|work area|quit requested|starting version' } | Select-Object -First 120 | ForEach-Object { Write-Host "    $($_.Trim())" }
            Get-Back (Get-Reserved $offset)
        }
        $asked = [regex]::Matches((Read-LogSince $offset), 'gave its room away; asked again').Count
        $gone = [regex]::Matches((Read-LogSince $offset), "doesn't give its room back").Count
        Write-Host "  the app asked for its room again $asked time(s), gave up $gone time(s)"
    } catch { $lost += 'error'; $why = "$_" }
    finally {
        if ($script:backdrop) { Stop-Process -Id $script:backdrop.Id -Force -ErrorAction SilentlyContinue }
        Close-Apps
        try { if ($script:run) { Stop-Dock $script:exe $script:run.Process } } catch { $lost += 'quit'; $why = "$why; $_" }
        $script:run = $null
    }
    $result = if ($lost.Count) { 'FAIL' } elseif ($script:nothing) { $why = $script:nothing; 'NOT JUDGED' } else { 'pass' }
    $script:nothing = ''
    $rows.Add([pscustomobject]@{ Case = $Name; Result = $result; Why = $why })
    Write-Host "$(if ($result -eq 'pass') { 'PASS' } else { "::error::$result" }) $Name$(if ($why) { ": $why" })"
}

function Test-DesignWay {
    [void](Set-DisplayResolution 1920 1080)
    $script:screen = [KaleoCi.Native]::GetSystemMetrics(1)
    Start-Sleep -Seconds 2
    $script:exe = Join-Path $DesignWay 'kaleo-dock-bench.exe'
    Write-Host "Screen $screen px high, the test build with glass anyway"
    $start = { $script:run = Start-Dock $script:exe 'renderer-limit,glass-anyway'; $script:holds = $true }
    $quit = { $script:holds = $false; Stop-Dock $script:exe $script:run.Process; $script:run = $null }
    $window = { $script:backdrop = Start-Backdrop '#FFFFFF' }
    $close = { Stop-Process -Id $script:backdrop.Id -Force; [void]$script:backdrop.WaitForExit(5000); $script:backdrop = $null }
    $look = { param([bool]$Light, [string]$Picture) Set-LightApps $Light; Send-SettingChange 'ImmersiveColorSet'; Set-ByOldCall $Picture }

    Set-ByOldCall $one
    Start-Sleep -Seconds 3
    Test-Steps 'a new start with no pause, nothing else' @(
        @{ Name = 'a first dock'; Do = $start }, @{ Name = 'Quit, and at once a second dock'; Do = { & $quit; & $start } }, @{ Name = 'a window over it'; Do = $window })
    # What Test-PopupTone does, after a part that ended with a Quit.
    $env:KALEO_BLUR = 'off'
    # It lost the room in one of a few tries (run 52214821075), so six times.
    foreach ($n in 1..6) {
        Test-Steps "the popup part's way, try $n" @(
            @{ Name = 'a first dock'; Do = $start }
            @{ Name = 'Quit, the scale to 125 and 100, and at once a second dock'; Do = { & $quit; Set-DisplayScale 125; Set-DisplayScale 100; & $start } }
            @{ Name = 'another picture'; Do = { Set-ByOldCall $two } }
            @{ Name = 'a window over it'; Do = $window }, @{ Name = 'closed'; Do = $close }
            @{ Name = 'the first picture'; Do = { Set-ByOldCall $one } }, @{ Name = 'a second window'; Do = $window })
    }
    Remove-Item Env:\KALEO_BLUR -ErrorAction SilentlyContinue
    # What Test-BlackBlurSwitcher does.
    Test-Steps "the switcher part's way" @(
        @{ Name = 'a first dock'; Do = $start }
        @{ Name = 'Quit, light, a picture, and at once a dock'; Do = { & $quit; & $look $true $two; & $start } }, @{ Name = 'a window over it'; Do = $window }
        @{ Name = 'Quit under that window, dark, a picture, and at once a dock'; Do = { & $quit; & $look $false $one; & $start } }, @{ Name = 'the same window'; Do = { } })
    Set-LightApps $true
    Test-Steps 'the scale changed while the dock runs' @(
        @{ Name = 'a dock'; Do = $start }, @{ Name = 'a maximised window'; Do = { [void](Open-Maximised) }; Drawn = $true }
        @{ Name = '125 percent, the window'; Do = { Set-DisplayScale 125; Start-Sleep -Seconds 4 }; Drawn = $true }
        @{ Name = '100 percent, the window'; Do = { Set-DisplayScale 100; Start-Sleep -Seconds 4 }; Drawn = $true })
    $size = { param([int]$Width, [int]$Height) [void](Set-DisplayResolution $Width $Height); $script:screen = [KaleoCi.Native]::GetSystemMetrics(1); Start-Sleep -Seconds 4; if ($screen -ne $Height) { $script:nothing = "the machine has no $Width by $Height" } }
    Test-Steps 'the resolution changed while the dock runs' @(
        @{ Name = 'a dock'; Do = $start }, @{ Name = 'a maximised window'; Do = { [void](Open-Maximised) }; Drawn = $true }
        @{ Name = '1600 by 900, the window'; Do = { & $size 1600 900 }; Drawn = $true }
        @{ Name = '1920 by 1080, the window'; Do = { & $size 1920 1080 }; Drawn = $true })
    Test-Steps 'End task, and at once a new start' @(
        @{ Name = 'a first dock'; Do = $start }
        @{ Name = 'ended, and at once a second dock'; Do = { $script:holds = $false; Stop-Process -Id $script:run.Process.Id -Force; & $start } }, @{ Name = 'a window over it'; Do = $window })
}

# The dock's window as Windows has it (its room for magnified icons included)
# and the part that shows.
function Get-Stand {
    $whole = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock'))
    $shows = Get-DockWindowRect
    "window $($whole.Left),$($whole.Top) to $($whole.Right),$($whole.Bottom), shows $($shows.Left),$($shows.Top) to $($shows.Right),$($shows.Bottom), the room $(Get-Room) px"
}
function Watch-Stand([double]$Seconds, [int]$EveryMs) {
    $clock = [Diagnostics.Stopwatch]::StartNew(); $last = ''
    while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
        $now = Get-Stand
        if ($now -ne $last -or $EveryMs -ge 1000) { Write-Host "    $(Get-Date -Format 'HH:mm:ss.fff') $now"; $last = $now }
        Start-Sleep -Milliseconds $EveryMs
    }
}

# How long the dock floats after a change of scale and what ends it (KD-638).
function Test-Floating {
    $exe = Join-Path $DesignWay 'kaleo-dock-bench.exe'
    $offset = Get-LogLength
    Write-Host '== the dock after a change of scale'
    try {
        $script:run = Start-Dock $exe 'renderer-limit,glass-anyway'
        Start-Sleep -Seconds 3
        Write-Host "  at 100 percent: $(Get-Stand)"
        Write-Host '  125 percent, each change of its place for 5 s:'
        Set-DisplayScale 125
        Watch-Stand 5 15
        Write-Host '  left alone for 60 s:'
        Watch-Stand 60 5000
        [void](Open-Maximised)
        Start-Sleep -Seconds 3
        Write-Host "  a new window over it: $(Get-Stand)"
        Close-Apps
        Start-Sleep -Seconds 4
        Write-Host "  that window closed: $(Get-Stand)"
        $placed = [regex]::Matches((Read-LogSince $offset), 'dock placed window=Rect \{ left: (-?\d+), top: (-?\d+)') | Select-Object -Last 1
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
        $whole = Get-WindowRect $hwnd; $shows = Get-DockWindowRect
        $x = $whole.Left + [int]$placed.Groups[1].Value - $shows.Left; $y = $whole.Top + [int]$placed.Groups[2].Value - $shows.Top
        $took = [KaleoCi.RoomKeys]::SetWindowPos($hwnd, [IntPtr]::Zero, $x, $y, 0, 0, 0x15) # size and order kept, not activated
        Write-Host "  put back by the check to $x,$y (the app placed it at $($placed.Groups[1].Value),$($placed.Groups[2].Value)), Windows took it: $took. For 10 s:"
        Watch-Stand 10 1000
        Write-Picture 'floating-put-back'
        Stop-Dock $exe $script:run.Process
        $script:run = Start-Dock $exe 'renderer-limit,glass-anyway'
        Start-Sleep -Seconds 3
        Write-Host "  Quit and start: $(Get-Stand)"
        Write-Host '  back to 100 percent, each change of its place for 5 s:'
        Set-DisplayScale 100
        Watch-Stand 5 15
        (Read-LogSince $offset) -split "`n" | Where-Object { $_ -match 'dock placed|dock band|Explorer restarted|registered with|work area changed' } | ForEach-Object { Write-Host "    $($_.Trim())" }
    } catch { $script:missed++; Write-Host "  error: $_" }
    finally {
        Close-Apps
        Set-DisplayScale 100
        try { if ($script:run) { Stop-Dock $exe $script:run.Process } } catch { $script:missed++; Write-Host "  the quit failed: $_" }
        $script:run = $null
    }
}

# The start of the popup part's way, whose dock had no room in 6 of 6 tries
# (run 52226113409): each way of waking Explorer in a start of its own, the
# first as a control with nothing done.
function Test-Ways {
    [void](Set-DisplayResolution 1920 1080)
    $script:screen = [KaleoCi.Native]::GetSystemMetrics(1)
    Set-ByOldCall $one
    Start-Sleep -Seconds 3
    $exe = Join-Path $DesignWay 'kaleo-dock-bench.exe'
    $deeper = { Send-Band 71; Send-Band 70 }
    $tries = @(
        @{ Name = 'nothing, 15 s'; Do = { }; Watch = 15 }
        @{ Name = 'the band again after 3 s'; Do = { Start-Sleep -Seconds 3; & $deeper }; Watch = 4 }
        @{ Name = 'the band again after 10 s'; Do = { Start-Sleep -Seconds 10; & $deeper }; Watch = 4 }
        @{ Name = 'the dock registered anew'; Do = {
                $data = New-AppBarData
                $data.hWnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
                $data.uCallbackMessage = 0x804B # APPBAR_CALLBACK
                [void][KaleoCi.Native]::SHAppBarMessage(1, [ref]$data) # ABM_REMOVE
                Write-Host "    registered: $([KaleoCi.Native]::SHAppBarMessage(0, [ref]$data))" # ABM_NEW
                Send-Band 70
            }; Watch = 5
        }
        @{ Name = "the taskbar's auto-hide off and on"; Do = { Set-TaskbarAutoHide $false; Start-Sleep -Milliseconds 300; Set-TaskbarAutoHide $true }; Watch = 5 }
        @{ Name = 'the broadcast of a new work area'; Do = {
                $result = [UIntPtr]::Zero
                [void][KaleoCi.RoomKeys]::SendMessageTimeoutW([IntPtr]0xFFFF, 0x001A, [UIntPtr]0x2F, $null, 2, 5000, [ref]$result)
            }; Watch = 5
        }
        # What Explorer did by itself when the room came back; the dock hides it.
        @{ Name = 'the taskbar shown, and hidden again by the dock'; Do = {
                [void][KaleoCi.Native]::ShowWindow([KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value), 4)
            }; Watch = 5
        }
        @{ Name = 'the work area set by the check'; Do = {
                $area = New-Object KaleoCi.Native+RECT
                [void][KaleoCi.Native]::SystemParametersInfoW(0x30, 0, [ref]$area, 0)
                $area.Bottom = $screen - 70
                Write-Host "    Windows took it: $([KaleoCi.Native]::SystemParametersInfoW(0x2F, 0, [ref]$area, 2))" # SPI_SETWORKAREA, said to all
            }; Watch = 8
        }
        @{ Name = 'a window opened and closed'; Do = { [void](Open-Maximised); Start-Sleep -Seconds 1; Close-Apps }; Watch = 6 }
        @{ Name = 'the dock quit and started once more'; Do = { Stop-Dock $exe $script:run.Process; $script:run = Start-Dock $exe 'renderer-limit,glass-anyway' }; Watch = 5 })
    $env:KALEO_BLUR = 'off'
    $table = @()
    foreach ($way in $tries) {
        Write-Host "== $($way.Name)"
        $offset = Get-LogLength
        try {
            $script:run = Start-Dock $exe 'renderer-limit,glass-anyway'
            Start-Sleep -Seconds 3
            Stop-Dock $exe $script:run.Process
            Set-DisplayScale 125; Set-DisplayScale 100
            $script:run = Start-Dock $exe 'renderer-limit,glass-anyway'
            $before = Watch-Room 1
            $state = 0
            [void][KaleoCi.RoomKeys]::SHQueryUserNotificationState([ref]$state)
            Write-Host "  $(Get-Date -Format 'HH:mm:ss.fff') the new dock: $($before -join ', '); auto-hide $(Get-TaskbarAutoHide), the taskbar shows $(Test-TaskbarVisible), Windows' notification state $state"
            if ((Get-Room) -ge 70) { $script:missed++; $table += "$($way.Name): NOT JUDGED, the room was there"; continue }
            & $way.Do
            $done = Get-Date -Format 'HH:mm:ss.fff'
            $seen = (Watch-Room $way.Watch) -join ', '
            Write-Host "  $done done: $seen"
            $table += "$($way.Name): $seen"
            (Read-LogSince $offset) -split "`n" | Where-Object { $_ -match 'dock band|gave its room|room back|Windows showed|Explorer restarted|registered with|work area changed' } | Select-Object -Last 25 | ForEach-Object { Write-Host "    $($_.Trim())" }
        } catch { $script:missed++; $table += "$($way.Name): error, $_" }
        finally {
            Close-Apps
            try { if ($script:run) { Stop-Dock $exe $script:run.Process } } catch { $script:missed++; $table += "$($way.Name): the quit failed, $_" }
            $script:run = $null
            Start-Sleep -Seconds 3
            Write-Host "  after Quit: $(Get-Room) px, the taskbar shows $(Test-TaskbarVisible)"
        }
    }
    Remove-Item Env:\KALEO_BLUR -ErrorAction SilentlyContinue
    Write-Host '### What gives the room back (a probe, no verdict)'
    $table | ForEach-Object { Write-Host "- $_" }
}

$env:KALEO_LOG = 'debug'
$script:missed = 0
try {
    powercfg /change monitor-timeout-ac 0
    $free = Get-Room
    $dock = Install-Dock $Installer
    $first = Start-Dock $dock
    Wait-Until -What 'settings.json' -Condition { Test-Path $settingsFile } | Out-Null
    Stop-Dock $dock $first.Process
    # The case is a dock that keeps its room, the one a new user gets.
    $settings = Get-Content $settingsFile -Raw | ConvertFrom-Json
    Write-Host "Screen $screen px high, dock size $($settings.dock.size), hide $($settings.dock.hide); before the dock's first start the room was $free px, after its Quit $(Get-Room) px"
    if ($settings.dock.hide -ne 'never') { Write-Host "::error::NOT JUDGED: the dock's hide is $($settings.dock.hide), not never"; exit 1 }
    if ($Ways) {
        Test-Ways | Out-Null
        Test-Floating | Out-Null
        # Its table is the last thing it prints; the settings go back below.
        if ($script:missed) { Write-Host "::error::$script:missed of the ways could not be tried"; exit 1 }
        exit 0
    }

    Test-Room 'nothing changes' { }
    Test-Room 'only the broadcast' { Send-SettingChange 'ImmersiveColorSet' }
    Test-Room 'light to dark apps' { Set-LightApps $false; Send-SettingChange 'ImmersiveColorSet' }
    Set-LightApps $true
    Test-Room 'a picture, the old call' { Set-ByOldCall $two }
    Test-Room 'a picture, as Settings sets it' { [KaleoCi.Walls]::Set($two, 4) }
    Test-Room 'a plain colour' { Set-ByOldCall '' }
    Test-Room 'a picture right before the start' { } { Set-ByOldCall $two }
    # Windows starts a killed Explorer by itself; if not, the script does.
    Test-Room 'Explorer starts again' {
        Get-Process explorer | Stop-Process -Force
        Start-Sleep -Seconds 3
        if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while (((Get-Room) -lt $dockRoom -or (Test-TaskbarVisible)) -and $clock.ElapsedMilliseconds -lt 20000) { Start-Sleep -Milliseconds 100 }
        Write-Host "  Explorer is back; the room is $(Get-Room) px after $($clock.ElapsedMilliseconds + 3000) ms"
    }
    Test-Room 'a picture, then End task' { [KaleoCi.Walls]::Set($two, 4) } -Kill
    # Chill (Alt+4) leaves Do Not Disturb alone. Once with its own picture
    # and once where the user keeps theirs in every Scene.
    foreach ($scene in @{ Name = "a Scene with its own picture"; May = 'yes'; Changes = $true }, @{ Name = 'a Scene that keeps the picture'; May = 'no'; Changes = $false }) {
        Edit-Settings { param($s) $s.scenes.on = $null; $s.wallpapers | Add-Member -NotePropertyName inScenes -NotePropertyValue $scene.May -Force }
        Test-Room $scene.Name {
            $was = [KaleoCi.Walls]::File()
            Send-SceneKey 4
            Wait-Until -TimeoutMs 10000 -What 'Chill is on' -Condition { (Get-Content $settingsFile -Raw | ConvertFrom-Json).scenes.on -eq 'chill' } | Out-Null
            $clock = [Diagnostics.Stopwatch]::StartNew()
            while ([KaleoCi.Walls]::File() -eq $was -and $clock.ElapsedMilliseconds -lt 5000) { Start-Sleep -Milliseconds 100 }
            $changed = [KaleoCi.Walls]::File() -ne $was
            $hide = (Get-Content $settingsFile -Raw | ConvertFrom-Json).dock.hide
            Write-Host "  the Scene changed the wallpaper: $changed; the dock's hide is $hide; the room is $(Get-Room) px"
            if ($changed -ne $scene.Changes) { $script:nothing = "the Scene changed the wallpaper: $changed" }
        }
    }
    if ($DesignWay) { Test-DesignWay }
} finally {
    Close-Apps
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
$wanted = if ($DesignWay) { 22 } else { 11 }
if ($rows.Count -lt $wanted) { Write-Host "::error::only $($rows.Count) of $wanted cases ran"; exit 1 }
if ($bad.Count -or $unjudged.Count) { exit 1 }
exit 0
