# The "Windows taskbar" tile: where the dock finds no tray it can mirror
# (neither Windows 11's nor Windows 10's), the pointer on the tile holds
# the Windows taskbar up, in front of the dock, for as long as the pointer
# is on the tile or the taskbar, and it goes again once the pointer is on
# neither. The bench build shows the tile on any Windows (windows-tray);
# the installed build shows it only where it is needed, which is on
# neither Windows we know. Every way out still gives the taskbar back.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms
$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
$TileName = "Other apps' icons:"

# A finger's tap and a key, for the tile's keyboard and touch cases
# (KD-177). The touch is injected the way island-pointer.ps1 does it.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
public static class TileInput {
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)]
    public struct POINTER_INFO {
        public uint pointerType; public uint pointerId; public uint frameId; public uint pointerFlags;
        public IntPtr sourceDevice; public IntPtr hwndTarget;
        public POINT ptPixelLocation; public POINT ptHimetricLocation;
        public POINT ptPixelLocationRaw; public POINT ptHimetricLocationRaw;
        public uint dwTime; public uint historyCount; public int InputData; public uint dwKeyStates;
        public ulong PerformanceCount; public int ButtonChangeType;
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct POINTER_TOUCH_INFO {
        public POINTER_INFO pointerInfo; public uint touchFlags; public uint touchMask;
        public RECT rcContact; public RECT rcContactRaw; public uint orientation; public uint pressure;
    }
    [DllImport("user32.dll", SetLastError = true)] static extern bool InitializeTouchInjection(uint maxCount, uint mode);
    [DllImport("user32.dll", SetLastError = true)] static extern bool InjectTouchInput(uint count, [In] POINTER_TOUCH_INFO[] contacts);
    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);

    /// A key, down and up, to whichever window has the keyboard.
    public static void Key(byte key) {
        keybd_event(key, 0, 0, UIntPtr.Zero);
        System.Threading.Thread.Sleep(30);
        keybd_event(key, 0, 2, UIntPtr.Zero); // KEYEVENTF_KEYUP
    }
    /// Keys held together (Win+T), down in order and up in reverse.
    public static void Keys(byte[] keys) {
        // The Windows key is an extended one (1); 2 is up.
        foreach (byte key in keys) keybd_event(key, 0, key == 0x5B ? 1u : 0u, UIntPtr.Zero);
        System.Threading.Thread.Sleep(30);
        for (int i = keys.Length - 1; i >= 0; i--) keybd_event(keys[i], 0, (keys[i] == 0x5B ? 1u : 0u) | 2u, UIntPtr.Zero);
    }

    const uint INRANGE = 0x2, INCONTACT = 0x4, DOWN = 0x10000, UP = 0x40000;
    static bool touchReady;
    static POINTER_TOUCH_INFO Contact(int x, int y, uint flags) {
        var c = new POINTER_TOUCH_INFO();
        c.pointerInfo.pointerType = 2; // PT_TOUCH
        c.pointerInfo.pointerFlags = flags;
        c.pointerInfo.ptPixelLocation.X = x; c.pointerInfo.ptPixelLocation.Y = y;
        c.touchMask = 0x7; // contact area, orientation, pressure
        c.rcContact.Left = x - 2; c.rcContact.Right = x + 2; c.rcContact.Top = y - 2; c.rcContact.Bottom = y + 2;
        c.orientation = 90; c.pressure = 32000;
        return c;
    }
    /// A finger's tap at (x, y), screen pixels. "" or why it could not be sent.
    public static string TouchTap(int x, int y) {
        if (!touchReady) {
            if (!InitializeTouchInjection(1, 3)) return "InitializeTouchInjection failed, error " + Marshal.GetLastWin32Error();
            touchReady = true;
        }
        if (!InjectTouchInput(1, new[] { Contact(x, y, DOWN | INRANGE | INCONTACT) })) return "the touch was not sent, error " + Marshal.GetLastWin32Error();
        System.Threading.Thread.Sleep(60);
        if (!InjectTouchInput(1, new[] { Contact(x, y, UP) })) return "the touch was not lifted, error " + Marshal.GetLastWin32Error();
        return "";
    }
}
}
'@

$failures = [System.Collections.Generic.List[string]]::new()
# A case that could not be judged here is no pass: it says NOT JUDGED in
# place of PASS, and the last line counts those and names them, so a green
# job in which a case tested nothing can't be read as that case passing.
$passed = [System.Collections.Generic.List[string]]::new()
$unjudged = [System.Collections.Generic.List[string]]::new()
function Skip-Case([string]$Why) {
    Write-Host "  NOT JUDGED: $Why"
    $script:judgedNothing = $true
}
function Record([string]$Name, [scriptblock]$Body) {
    Write-Host "::group::$Name"
    $script:judgedNothing = $false
    try {
        & $Body
        if ($script:judgedNothing) {
            $unjudged.Add($Name)
            Write-Host "NOT JUDGED $Name"
        } else {
            $passed.Add($Name)
            Write-Host "PASS $Name"
        }
    } catch {
        $failures.Add("$Name : $_")
        Write-Host "::error::FAIL $Name : $_"
    } finally {
        Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue | Stop-Process -Force
        Start-Sleep -Milliseconds 500
        if (Test-Path $script:Watchdog) { Start-Process -FilePath $script:Watchdog -ArgumentList '--restore' -Wait -NoNewWindow }
        Write-Host '::endgroup::'
    }
}
function Assert([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }

function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Get-Taskbar { [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value) }
function Test-TaskbarUp { [KaleoCi.Native]::IsWindowVisible((Get-Taskbar)) }
function Find-Tile {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    # By the start of its name: an older build's tile says "point here to
    # show the Windows taskbar", this one's "show the Windows taskbar".
    $all = $Uia::FromHandle($hwnd).FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition)
    foreach ($element in $all) {
        if ($element.Current.Name -like "$TileName*") { return $element }
    }
    return $null
}
function Get-Middle($Element) {
    $box = $Element.Current.BoundingRectangle
    return @([int]($box.X + $box.Width / 2), [int]($box.Y + $box.Height / 2))
}
function Get-TaskbarRect {
    $rect = New-Object KaleoCi.Native+RECT
    [void][KaleoCi.Native]::GetWindowRect((Get-Taskbar), [ref]$rect)
    return $rect
}

$null = Install-Dock $Installer
$dock = Find-InstalledDock
$installDir = Split-Path $dock
$script:Watchdog = Join-Path $installDir 'kaleo-watchdog.exe'
$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$build = [int](Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').CurrentBuildNumber
Write-Host "Windows build $build"
$screenW = [KaleoCi.Native]::GetSystemMetrics(0)
$screenH = [KaleoCi.Native]::GetSystemMetrics(1)

Record 'The installed dock has the tile only where other apps'' icons cannot show' {
    $run = Start-Dock $dock
    Wait-Until -TimeoutMs 10000 -What 'the taskbar hidden' -Condition { -not (Test-TaskbarUp) } | Out-Null
    Start-Sleep -Seconds 2
    $tile = Find-Tile
    # Windows 11's tray and Windows 10's are both mirrored.
    Assert ($null -eq $tile) "the dock mirrors other apps' icons on this Windows (build $build), so the tile should not be there"
    Stop-Dock $dock $run.Process
}

# The net itself: a dock whose mirror finds no tray shows the tile by
# itself. The test build gives up at once (no-tray-found) where the
# installed one tries for half a minute first; the tile then comes the
# way it does there, by the page asking again when the icons are told.
Record 'A dock whose mirror finds no tray shows the tile by itself' {
    $at = Get-LogLength
    # Nobody points at the tile: the pointer is put away from the dock
    # first. The case took it as it was left, and on build 26100 (run
    # 51580033475) the taskbar was up in the one instant it was read.
    Send-PointerTo ($screenW / 2) ($screenH / 3)
    $run = Start-Dock $bench 'renderer-limit,no-tray-found'
    try {
        Wait-Until -TimeoutMs 10000 -What 'the taskbar hidden' -Condition { -not (Test-TaskbarUp) } | Out-Null
        Wait-Until -TimeoutMs 15000 -What 'the mirror giving up' -Condition { (Read-LogSince $at) -match 'the test build finds no tray' } | Out-Null
        $script:tile = $null
        $came = $true
        try {
            Wait-Until -TimeoutMs 10000 -What 'the tile' -Condition { $script:tile = Find-Tile; $null -ne $script:tile } | Out-Null
        } catch { $came = $false }
        Assert $came 'the tile should come once the mirror has given up finding a tray'
        # Looked at for two seconds, not once: a taskbar that comes up for
        # a moment as the tile appears is what a person would see. Any
        # look that finds it up fails the case.
        #
        # What put it up is said beside the verdict, not judged. Run
        # 51752052594 went red here with the taskbar up in 1 of 64 looks,
        # about 300 ms after the start's hide, and nothing in the log to
        # say whether the tile held it or Windows showed it once more and
        # the dock hid it (win/rehide.rs). So each show is timed, and the
        # dock's own lines about it are counted and printed.
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $looks = 0; $upFor = 0; $upSince = -1; $inRow = 0
        $shows = New-Object System.Collections.Generic.List[object]
        while ($clock.ElapsedMilliseconds -lt 2000) {
            $looks++
            $now = [int]$clock.ElapsedMilliseconds
            if (Test-TaskbarUp) {
                $upFor++
                $inRow++
                if ($upSince -lt 0) { $upSince = $now }
            } elseif ($upSince -ge 0) {
                $shows.Add([pscustomobject]@{ At = $upSince; Ms = $now - $upSince; Looks = $inRow })
                $upSince = -1; $inRow = 0
            }
            Start-Sleep -Milliseconds 20
        }
        if ($upSince -ge 0) { $shows.Add([pscustomobject]@{ At = $upSince; Ms = [int]$clock.ElapsedMilliseconds - $upSince; Looks = $inRow }) }
        $lines = (Read-LogSince $at) -split "`n"
        $held = @($lines | Where-Object { $_ -match 'windows taskbar tile: the taskbar is held up' }).Count
        $answered = @($lines | Where-Object { $_ -match 'taskbar: Windows showed it again' })
        $longest = 0
        foreach ($show in $shows) { if ($show.Looks -gt $longest) { $longest = $show.Looks } }
        if ($shows.Count) {
            $pointer = [System.Windows.Forms.Cursor]::Position
            $box = if ($script:tile) { "$($script:tile.Current.BoundingRectangle)" } else { 'no tile' }
            $each = ($shows | ForEach-Object { "at $($_.At) ms in $($_.Looks) look(s) in a row, for at most $($_.Ms) ms" }) -join '; '
            Write-Host "  the taskbar was up in $upFor of $looks looks over 2 s after the tile came: $each; the pointer is at $($pointer.X),$($pointer.Y), the tile at $box"
            Write-Host "  the dock's log since its start: the tile held the taskbar up $held time(s); Windows showed the taskbar again and the dock hid it $($answered.Count) time(s)"
            $answered | Select-Object -Last 10 | ForEach-Object { Write-Host "    log | $($_.Trim())" }
            $lines | Where-Object { $_ -match 'windows taskbar tile|taskbar|tray icons|WARN|ERROR' } | Select-Object -Last 25 | ForEach-Object { Write-Host "    log | $($_.Trim())" }
        }
        # The orchestrator's ruling, 25 Dec (passed on by KD Tester): a
        # show the dock's hook answered passes, with ONE look as the limit.
        # A show seen in two looks in a row fails, whoever made it,
        # because the owner sees a flash too. Looks are 20 ms apart.
        Assert ($held -eq 0) "the tile holds the taskbar up only for a pointer or the keyboard, and neither was on it: its log says it held the taskbar up $held time(s)"
        Assert ($longest -le 1) "the taskbar stays hidden while nobody points at the tile, for two seconds after it came: it was up in $longest looks in a row"
        Assert ($shows.Count -le $answered.Count) "a taskbar seen up for an instant has to be Windows' own show, which the dock hides and says in its log: seen $($shows.Count) time(s), said $($answered.Count) time(s)"
    } finally {
        Stop-Dock $bench $run.Process
    }
}

Record 'The pointer on the tile holds the taskbar up, in front of the dock, and lets it go' {
    $at = Get-LogLength
    $run = Start-Dock $bench 'renderer-limit,windows-tray'
    Wait-Until -TimeoutMs 10000 -What 'the taskbar hidden' -Condition { -not (Test-TaskbarUp) } | Out-Null
    $tile = $null
    Wait-Until -TimeoutMs 10000 -What 'the tile' -Condition { $script:tile = Find-Tile; $null -ne $script:tile } | Out-Null
    $x, $y = Get-Middle $script:tile
    Send-PointerTo ($screenW / 2) ($screenH / 3)
    Start-Sleep -Milliseconds 400
    $timer = [Diagnostics.Stopwatch]::StartNew()
    Send-PointerTo $x $y
    Wait-Until -TimeoutMs 2000 -What 'the taskbar up' -Condition { Test-TaskbarUp } | Out-Null
    Write-Host "  the taskbar was up $($timer.ElapsedMilliseconds) ms after the pointer reached the tile"
    Start-Sleep -Milliseconds 500
    $bar = Get-TaskbarRect
    Write-Host "  taskbar at $($bar.Left),$($bar.Top)-$($bar.Right),$($bar.Bottom)"
    # The tray's end of the taskbar takes the click there, not the dock.
    $trayX = $bar.Right - 60
    $trayY = [int](($bar.Top + $bar.Bottom) / 2)
    Assert ((Get-WindowAtPoint $trayX $trayY) -eq (Get-Taskbar)) "the taskbar should take a click at its tray ($trayX,$trayY)"
    # Onto the taskbar and along it: it stays.
    Send-PointerTo ($bar.Left + [int](($bar.Right - $bar.Left) / 2)) $trayY
    Start-Sleep -Milliseconds 300
    Send-PointerTo $trayX $trayY
    Start-Sleep -Seconds 2
    Assert (Test-TaskbarUp) 'the taskbar should stay up while the pointer is on it'
    # Off both: it goes within the grace and a look.
    $timer.Restart()
    Send-PointerTo ($screenW / 2) ($screenH / 3)
    Wait-Until -TimeoutMs 3000 -What 'the taskbar hidden again' -Condition { -not (Test-TaskbarUp) } | Out-Null
    $goneMs = $timer.ElapsedMilliseconds
    Write-Host "  the taskbar went $goneMs ms after the pointer left it"
    Assert ($goneMs -ge 500) "the taskbar went after $goneMs ms; it should wait the grace (700 ms)"
    # Hidden by the dock again, not fought: it stays hidden.
    Start-Sleep -Seconds 3
    Assert (-not (Test-TaskbarUp)) 'the taskbar should stay hidden after the hold'
    $log = Read-LogSince $at
    Assert ($log -match 'windows taskbar tile: the taskbar is held up') 'the dock should log the hold'
    Assert ($log -notmatch 'the taskbar keeps coming back') 'the hold must not count as a fight with another taskbar tool'
    Stop-Dock $bench $run.Process
    Assert (Test-TaskbarUp) 'the taskbar should be back after Quit'
}

Record 'A quit while the tile holds the taskbar up gives it back' {
    $run = Start-Dock $bench 'renderer-limit,windows-tray'
    Wait-Until -TimeoutMs 10000 -What 'the taskbar hidden' -Condition { -not (Test-TaskbarUp) } | Out-Null
    $tile = $null
    Wait-Until -TimeoutMs 10000 -What 'the tile' -Condition { $script:tile = Find-Tile; $null -ne $script:tile } | Out-Null
    $x, $y = Get-Middle $script:tile
    Send-PointerTo $x $y
    Wait-Until -TimeoutMs 2000 -What 'the taskbar up' -Condition { Test-TaskbarUp } | Out-Null
    $null = $run.Process.Handle
    Start-Process -FilePath $bench -ArgumentList '--quit' -NoNewWindow
    Wait-Until -TimeoutMs 15000 -What 'dock exit' -Condition { $run.Process.HasExited } | Out-Null
    Assert ($run.Process.ExitCode -eq 0) ('Quit ended the dock with 0x{0:x8}, not 0' -f $run.Process.ExitCode)
    Send-PointerTo ($screenW / 2) ($screenH / 3)
    Start-Sleep -Seconds 2
    Assert (Test-TaskbarUp) 'the taskbar should be back after Quit, with the pointer away'
}

# KD-177: the tile could only be reached with a mouse, and the taskbar
# went 700 ms after the pointer left the tile, sooner than a pointer gets
# to a taskbar on another edge. Enter and a tap on the tile bring the
# taskbar up as well, and it waits three seconds for the pointer (or the
# keyboard) before it goes. Each case is the net's own dock: its mirror
# finds no tray (no-tray-found).
function Start-TileDock {
    $run = Start-Dock $bench 'renderer-limit,no-tray-found'
    Wait-Until -TimeoutMs 10000 -What 'the taskbar hidden' -Condition { -not (Test-TaskbarUp) } | Out-Null
    $script:tile = $null
    Wait-Until -TimeoutMs 25000 -What 'the tile' -Condition { $script:tile = Find-Tile; $null -ne $script:tile } | Out-Null
    Send-PointerTo ($screenW / 2) ($screenH / 3)
    Start-Sleep -Milliseconds 500
    return $run
}

# The window in front: its class and the process it is of.
function Get-Front {
    $hwnd = [KaleoCi.Native]::GetForegroundWindow()
    if ($hwnd -eq [IntPtr]::Zero) { return [pscustomobject]@{ Class = 'no window'; Process = '' } }
    $class = New-Object Text.StringBuilder 128
    [void][KaleoCi.Layers]::GetClassNameW($hwnd, $class, 128)
    [uint32]$id = 0
    [void][KaleoCi.Layers]::GetWindowThreadProcessId($hwnd, [ref]$id)
    $name = if ($id -ne 0) { (Get-Process -Id $id -ErrorAction SilentlyContinue).ProcessName }
    return [pscustomobject]@{ Class = "$class"; Process = "$name" }
}
function Test-StartInFront { 'StartMenuExperienceHost', 'SearchHost', 'SearchApp' -contains (Get-Front).Process }

# What each keyboard case begins with, before its dock is up. In run
# 52181846179 all four judged nothing, the keyboard was in a 'Search box'
# after Win+T, and nothing closed it between the cases (KD-620). Start or
# search in front is closed with Esc, and said; so an open one costs one
# case at most, and the case it is found in tells which one left it.
function Clear-Front {
    $front = Get-Front
    if (-not (Test-StartInFront)) {
        Write-Host "  in front as the case begins: $($front.Class) ($($front.Process))"
        return
    }
    Write-Host "  Start or search was open as the case began: $($front.Class) ($($front.Process)); Esc is pressed"
    [KaleoCi.TileInput]::Key(0x1B)
    try {
        Wait-Until -TimeoutMs 3000 -What 'Start closed' -Condition { -not (Test-StartInFront) } | Out-Null
    } catch {
        $front = Get-Front
        Write-Host "  it stayed open after Esc: $($front.Class) ($($front.Process))"
    }
}

# The keyboard on the tile, as a person gets it there: Win+T gives the dock
# the keyboard (its page, not only its window), and from there the tile is
# a Tab stop like every other. The check moves on to it in one step. False
# where that could not be done from here; the case then judges nothing.
function Set-KeyboardOnTile {
    $focused = { try { [Windows.Automation.AutomationElement]::FocusedElement.Current.Name } catch { '' } }
    $way = [System.Collections.Generic.List[string]]::new()
    $before = Get-Front
    $since = Get-LogLength
    [KaleoCi.TileInput]::Keys(@(0x5B, 0x54)) # Win+T
    try {
        Wait-Until -TimeoutMs 5000 -What 'the dock with the keyboard after Win+T' -Condition { [KaleoCi.Native]::GetForegroundWindow() -eq (Get-DockHwnd) } | Out-Null
        # Tab, as a person presses it, until the tile has the keyboard. The
        # tray is at the dock's end: back from the first item is shorter.
        foreach ($keys in @(@(0x10, 0x09), @(0x09))) {
            for ($press = 0; $press -lt 40 -and (& $focused) -notlike "$TileName*"; $press++) {
                [KaleoCi.TileInput]::Keys([byte[]]$keys)
                Start-Sleep -Milliseconds 120
                $way.Add((& $focused))
                if ([KaleoCi.Native]::GetForegroundWindow() -ne (Get-DockHwnd)) { break }
            }
            if ((& $focused) -like "$TileName*") { break }
            # The keyboard left the dock on the way: once more from Win+T, the other way round.
            [KaleoCi.TileInput]::Keys(@(0x5B, 0x54))
            Start-Sleep -Milliseconds 500
        }
        if ((& $focused) -notlike "$TileName*") { throw 'Tab never reached the tile' }
    } catch {
        # Who had the keyboard before the press and who has it now, and
        # whether the dock heard the press: Start that was open already is
        # the machine's, one that Win+T opened would be the dock's.
        $after = Get-Front
        Write-Host "  in front before Win+T: $($before.Class) ($($before.Process)); now: $($after.Class) ($($after.Process))"
        $heard = @((Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'shortcuts: |WARN|ERROR' })
        if ($heard.Count -eq 0) { Write-Host '  the dock logged no shortcut since the press' }
        $heard | Select-Object -Last 8 | ForEach-Object { Write-Host "    log | $($_.Trim())" }
        Skip-Case "the check could not put the keyboard on the tile ($($_.Exception.Message); focus is on '$(& $focused)'; the way: $(($way | Select-Object -Last 12) -join ' > '))"
        return $false
    }
    Write-Host "  the keyboard is on '$(& $focused)' after $($way.Count) press(es) of Tab"
    return $true
}

function Find-TaskbarMenu {
    # Windows' own menus are windows of this class. One that is kept
    # hidden may stand before the one that shows.
    $menu = [IntPtr]::Zero
    while (($menu = [KaleoCi.Native]::FindWindowExW([IntPtr]::Zero, $menu, '#32768', [NullString]::Value)) -ne [IntPtr]::Zero) {
        if ([KaleoCi.Native]::IsWindowVisible($menu)) { return $true }
    }
    return $false
}

# A right click at a point, with real input.
function Send-RightClick($Place) {
    Send-PointerTo $Place.X $Place.Y
    Start-Sleep -Milliseconds 300
    [KaleoCi.Native]::mouse_event(0x0008, 0, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.Native]::mouse_event(0x0010, 0, 0, 0, [UIntPtr]::Zero)
}

# Opens a menu of Windows' own kind on the taskbar by a right click, and
# returns the place that gave one: the clock first (on Windows 10 its menu
# is the taskbar's own), then the strip at the bar's far end, then places
# along the bar (a button of an app there gives a jump list, which is not
# such a menu). $null where none of them did. Run 51572850327 tried one
# place only, 60% along the bar, got nothing and judged nothing.
function Open-TaskbarMenu {
    $bar = Get-TaskbarRect
    $y = [int](($bar.Top + $bar.Bottom) / 2)
    $places = [System.Collections.Generic.List[object]]::new()
    $notify = [KaleoCi.Native]::FindWindowExW((Get-Taskbar), [IntPtr]::Zero, 'TrayNotifyWnd', [NullString]::Value)
    $clock = if ($notify -ne [IntPtr]::Zero) { [KaleoCi.Native]::FindWindowExW($notify, [IntPtr]::Zero, 'TrayClockWClass', [NullString]::Value) } else { [IntPtr]::Zero }
    if ($clock -ne [IntPtr]::Zero) {
        $at = New-Object KaleoCi.Native+RECT
        [void][KaleoCi.Native]::GetWindowRect($clock, [ref]$at)
        $places.Add(@{ Name = 'the clock'; X = [int](($at.Left + $at.Right) / 2); Y = [int](($at.Top + $at.Bottom) / 2) })
    }
    $places.Add(@{ Name = 'the strip at the far end of the bar'; X = $bar.Right - 2; Y = $y })
    foreach ($share in 60, 75, 45, 85) {
        $places.Add(@{ Name = "the bar at $share% of its width"; X = $bar.Left + [int](($bar.Right - $bar.Left) * $share / 100); Y = $y })
    }
    foreach ($place in $places) {
        if (-not (Test-TaskbarUp)) { Write-Host '  the taskbar went while a menu was looked for'; return $null }
        Send-RightClick $place
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ($clock.ElapsedMilliseconds -lt 1500 -and -not (Find-TaskbarMenu)) { Start-Sleep -Milliseconds 50 }
        if (Find-TaskbarMenu) {
            Write-Host "  a menu of Windows' own kind opened by a right click on $($place.Name)"
            return $place
        }
        Write-Host "  no such menu by a right click on $($place.Name)"
    }
    return $null
}

# What the dock logged of the tile since $Since, for a case that failed.
function Write-TileLog([long]$Since) {
    (Read-LogSince $Since) -split "`n" | Where-Object { $_ -match 'windows taskbar tile|Esc|WARN|ERROR' } | Select-Object -Last 15 | ForEach-Object { Write-Host "    log | $($_.Trim())" }
}

Record 'The way from the tile to the taskbar may take longer than the grace' {
    $run = Start-TileDock
    try {
        $x, $y = Get-Middle $script:tile
        Send-PointerTo $x $y
        Wait-Until -TimeoutMs 2000 -What 'the taskbar up' -Condition { Test-TaskbarUp } | Out-Null
        # Off the tile, nowhere near the taskbar, for twice the grace.
        Send-PointerTo ($screenW / 2) ($screenH / 3)
        Start-Sleep -Milliseconds 1500
        Assert (Test-TaskbarUp) 'the taskbar should still be up 1.5 s after the pointer left the tile, on its way'
        $bar = Get-TaskbarRect
        Send-PointerTo ($bar.Right - 60) ([int](($bar.Top + $bar.Bottom) / 2))
        Start-Sleep -Seconds 4
        Assert (Test-TaskbarUp) 'the taskbar should stay up while the pointer is on it, past the three seconds'
        $timer = [Diagnostics.Stopwatch]::StartNew()
        Send-PointerTo ($screenW / 2) ($screenH / 3)
        Wait-Until -TimeoutMs 3000 -What 'the taskbar hidden again' -Condition { -not (Test-TaskbarUp) } | Out-Null
        Write-Host "  the taskbar went $($timer.ElapsedMilliseconds) ms after the pointer left it"
    } finally { Stop-Dock $bench $run.Process }
}

Record 'A pointer that never reaches the taskbar: it goes after three seconds' {
    $run = Start-TileDock
    try {
        $x, $y = Get-Middle $script:tile
        Send-PointerTo $x $y
        Wait-Until -TimeoutMs 2000 -What 'the taskbar up' -Condition { Test-TaskbarUp } | Out-Null
        $timer = [Diagnostics.Stopwatch]::StartNew()
        Send-PointerTo ($screenW / 2) ($screenH / 3)
        Wait-Until -TimeoutMs 6000 -What 'the taskbar hidden again' -Condition { -not (Test-TaskbarUp) } | Out-Null
        $goneMs = $timer.ElapsedMilliseconds
        Write-Host "  the taskbar went $goneMs ms after the pointer left the tile"
        Assert ($goneMs -ge 2500 -and $goneMs -le 4500) "the taskbar went after $goneMs ms; it should wait three seconds for the pointer"
    } finally { Stop-Dock $bench $run.Process }
}

Record 'A tap on the tile brings the taskbar up' {
    $run = Start-TileDock
    try {
        $x, $y = Get-Middle $script:tile
        $sent = [KaleoCi.TileInput]::TouchTap($x, $y)
        if ($sent) {
            Skip-Case "this machine takes no injected touch ($sent)"
        } else {
            $timer = [Diagnostics.Stopwatch]::StartNew()
            Wait-Until -TimeoutMs 2000 -What 'the taskbar up after a tap' -Condition { Test-TaskbarUp } | Out-Null
            Write-Host "  the taskbar was up $($timer.ElapsedMilliseconds) ms after the tap"
            Start-Sleep -Milliseconds 1500
            Assert (Test-TaskbarUp) 'the taskbar should still be up 1.5 s after the tap'
            # It is there to be used: its tray end takes what lands on it.
            $bar = Get-TaskbarRect
            $trayX = $bar.Right - 60
            $trayY = [int](($bar.Top + $bar.Bottom) / 2)
            Assert ((Get-WindowAtPoint $trayX $trayY) -eq (Get-Taskbar)) "the taskbar should take a tap at its tray ($trayX,$trayY)"
            # Nothing touched it: gone three seconds after the tap or so.
            Wait-Until -TimeoutMs 5000 -What 'the taskbar hidden again' -Condition { -not (Test-TaskbarUp) } | Out-Null
            $goneMs = $timer.ElapsedMilliseconds
            Write-Host "  the taskbar went $goneMs ms after the tap"
            Assert ($goneMs -ge 2500) "the taskbar went $goneMs ms after the tap; it should wait three seconds"
        }
    } finally {
        Send-PointerTo ($screenW / 2) ($screenH / 3)
        Stop-Dock $bench $run.Process
    }
}

Record 'Enter on the tile brings the taskbar up and hands it the keyboard' {
    Clear-Front
    $at = Get-LogLength
    $run = Start-TileDock
    try {
        if (Set-KeyboardOnTile) {
            [KaleoCi.TileInput]::Key(0x0D) # Enter
            Wait-Until -TimeoutMs 2000 -What 'the taskbar up after Enter' -Condition { Test-TaskbarUp } | Out-Null
            Wait-Until -TimeoutMs 2000 -What 'the keyboard in the taskbar' -Condition { [KaleoCi.Native]::GetForegroundWindow() -eq (Get-Taskbar) } | Out-Null
            # No pointer comes: the keyboard there keeps it, past the three seconds.
            Start-Sleep -Seconds 5
            Assert (Test-TaskbarUp) 'the taskbar should stay up while it has the keyboard'
            Assert ((Read-LogSince $at) -match 'windows taskbar tile: the taskbar is held up[^\n]*keyboard=true|keyboard=true[^\n]*windows taskbar tile: the taskbar is held up') 'the dock should log the hold as the keyboard''s'
            # Esc is the keyboard's way out: the taskbar hides at once and
            # the dock has the keyboard again, where it was before Enter.
            [KaleoCi.TileInput]::Key(0x1B) # Esc
            Wait-Until -TimeoutMs 2000 -What 'the taskbar hidden after Esc' -Condition { -not (Test-TaskbarUp) } | Out-Null
            Wait-Until -TimeoutMs 2000 -What 'the keyboard back in the dock after Esc' -Condition { [KaleoCi.Native]::GetForegroundWindow() -eq (Get-DockHwnd) } | Out-Null
            Assert ((Read-LogSince $at) -match 'windows taskbar tile: Esc, the keyboard goes back to the dock') 'the dock should log the Esc'
            # Enter again, and this time the keyboard goes elsewhere (a
            # click on the desktop): the taskbar goes within the grace.
            [KaleoCi.TileInput]::Key(0x0D)
            Wait-Until -TimeoutMs 2000 -What 'the taskbar up after a second Enter' -Condition { Test-TaskbarUp } | Out-Null
            Wait-Until -TimeoutMs 2000 -What 'the keyboard in the taskbar again' -Condition { [KaleoCi.Native]::GetForegroundWindow() -eq (Get-Taskbar) } | Out-Null
            Send-PointerTo ($screenW / 2) ($screenH / 3)
            [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
            [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
            Wait-Until -TimeoutMs 4000 -What 'the taskbar hidden once the keyboard left it' -Condition { -not (Test-TaskbarUp) } | Out-Null
            # Esc is given back with the hold: a press now is not ours.
            Assert ((Read-LogSince $at) -notmatch 'Esc could not be held') 'Esc should have been held each time'
        }
    } catch {
        Write-TileLog $at
        throw
    } finally { Stop-Dock $bench $run.Process }
}

Record 'A quit while Enter holds the taskbar up gives it back, with the keyboard where it was' {
    Clear-Front
    $at = Get-LogLength
    $run = Start-TileDock
    $quit = $false
    try {
        if (Set-KeyboardOnTile) {
            [KaleoCi.TileInput]::Key(0x0D)
            Wait-Until -TimeoutMs 2000 -What 'the taskbar up after Enter' -Condition { Test-TaskbarUp } | Out-Null
            Wait-Until -TimeoutMs 2000 -What 'the keyboard in the taskbar' -Condition { [KaleoCi.Native]::GetForegroundWindow() -eq (Get-Taskbar) } | Out-Null
            $null = $run.Process.Handle
            Start-Process -FilePath $bench -ArgumentList '--quit' -NoNewWindow
            Wait-Until -TimeoutMs 15000 -What 'dock exit' -Condition { $run.Process.HasExited } | Out-Null
            $quit = $true
            Assert ($run.Process.ExitCode -eq 0) ('Quit ended the dock with 0x{0:x8}, not 0' -f $run.Process.ExitCode)
            Start-Sleep -Seconds 2
            Assert (Test-TaskbarUp) 'the taskbar should be back after Quit'
            Assert ([KaleoCi.Native]::GetForegroundWindow() -eq (Get-Taskbar)) 'the keyboard should still be in the taskbar, where it was when the dock quit'
            # Esc is Windows' own again: the dock's hold on it went with the dock.
            [KaleoCi.TileInput]::Key(0x1B)
            Start-Sleep -Milliseconds 500
            Assert (Test-TaskbarUp) 'Esc after Quit should hide nothing: the taskbar is Windows'' own again'
        }
    } catch {
        Write-TileLog $at
        throw
    } finally { if (-not $quit) { Stop-Dock $bench $run.Process } }
}

# Tester round 1Y, from reading: with the mouse resting on the tile while
# Enter holds the taskbar up, nothing looked when to let go, so the
# taskbar and Esc stayed held after the person had moved on by keyboard.
# The keyboard's hold goes when the keyboard leaves the taskbar, whatever
# the mouse does.
Record 'Enter with the mouse resting on the tile: the taskbar goes once the keyboard has left it' {
    Clear-Front
    $at = Get-LogLength
    $run = Start-TileDock
    try {
        $x, $y = Get-Middle $script:tile
        Send-PointerTo $x $y
        Wait-Until -TimeoutMs 2000 -What 'the taskbar up under the mouse' -Condition { Test-TaskbarUp } | Out-Null
        if (Set-KeyboardOnTile) {
            [KaleoCi.TileInput]::Key(0x0D) # Enter
            Wait-Until -TimeoutMs 2000 -What 'the keyboard in the taskbar' -Condition { [KaleoCi.Native]::GetForegroundWindow() -eq (Get-Taskbar) } | Out-Null
            Start-Sleep -Seconds 4
            Assert (Test-TaskbarUp) 'the taskbar should stay up while it has the keyboard'
            # On by keyboard: Win+T gives the dock the keyboard. The mouse
            # has not moved, and is on the tile and on the taskbar.
            $timer = [Diagnostics.Stopwatch]::StartNew()
            [KaleoCi.TileInput]::Keys(@(0x5B, 0x54))
            Wait-Until -TimeoutMs 4000 -What 'the taskbar hidden once the keyboard left it, with the mouse still on the tile' -Condition { -not (Test-TaskbarUp) } | Out-Null
            Write-Host "  the taskbar went $($timer.ElapsedMilliseconds) ms after the keyboard left it"
            Start-Sleep -Seconds 2
            Assert (-not (Test-TaskbarUp)) 'the taskbar should stay hidden: the mouse has not moved'
            # Esc went with the hold: a press now is not the tile's.
            $escapes = [regex]::Matches((Read-LogSince $at), 'windows taskbar tile: Esc').Count
            [KaleoCi.TileInput]::Key(0x1B)
            Start-Sleep -Milliseconds 500
            Assert ([regex]::Matches((Read-LogSince $at), 'windows taskbar tile: Esc').Count -eq $escapes) 'Esc should no longer be held by the tile'
        }
    } catch {
        Write-TileLog $at
        throw
    } finally {
        Send-PointerTo ($screenW / 2) ($screenH / 3)
        Stop-Dock $bench $run.Process
    }
}

# And while Enter holds it, Esc with a menu of the taskbar open closes that
# menu first, as everywhere in Windows; only the next Esc leaves the
# taskbar.
Record 'Esc with a menu of the taskbar open closes the menu first, the next Esc leaves the taskbar' {
    Clear-Front
    $at = Get-LogLength
    $run = Start-TileDock
    try {
        if (Set-KeyboardOnTile) {
            [KaleoCi.TileInput]::Key(0x0D) # Enter
            Wait-Until -TimeoutMs 2000 -What 'the taskbar up after Enter' -Condition { Test-TaskbarUp } | Out-Null
            Wait-Until -TimeoutMs 2000 -What 'the keyboard in the taskbar' -Condition { [KaleoCi.Native]::GetForegroundWindow() -eq (Get-Taskbar) } | Out-Null
            # A menu of the taskbar's, by a right click on it.
            $place = Open-TaskbarMenu
            if ($null -eq $place) {
                Skip-Case 'no right click on the taskbar opened a menu of Windows'' own kind on this Windows'
            } else {
                # Past a look of the dock (200 ms), and before one: both ways the menu gets it.
                Start-Sleep -Milliseconds 600
                [KaleoCi.TileInput]::Key(0x1B)
                Wait-Until -TimeoutMs 2000 -What 'the menu closed by Esc' -Condition { -not (Find-TaskbarMenu) } | Out-Null
                Start-Sleep -Milliseconds 800
                Assert (Test-TaskbarUp) 'the taskbar should still be up after the Esc that closed its menu'
                Assert ((Read-LogSince $at) -notmatch 'windows taskbar tile: Esc, the keyboard goes back to the dock') 'that Esc should not have left the taskbar'
                # A second menu, and Esc at once, before the dock has looked.
                Send-RightClick $place
                Wait-Until -TimeoutMs 3000 -What 'a second menu of the taskbar' -Condition { Find-TaskbarMenu } | Out-Null
                [KaleoCi.TileInput]::Key(0x1B)
                Wait-Until -TimeoutMs 2000 -What 'the second menu closed by Esc' -Condition { -not (Find-TaskbarMenu) } | Out-Null
                Start-Sleep -Milliseconds 800
                Assert (Test-TaskbarUp) 'the taskbar should still be up after the Esc that closed its second menu'
                # No menu now: this Esc is the tile's.
                Wait-Until -TimeoutMs 2000 -What 'the keyboard in the taskbar again' -Condition { [KaleoCi.Native]::GetForegroundWindow() -eq (Get-Taskbar) } | Out-Null
                Start-Sleep -Milliseconds 400
                [KaleoCi.TileInput]::Key(0x1B)
                Wait-Until -TimeoutMs 2000 -What 'the taskbar hidden after the next Esc' -Condition { -not (Test-TaskbarUp) } | Out-Null
                Wait-Until -TimeoutMs 2000 -What 'the keyboard back in the dock' -Condition { [KaleoCi.Native]::GetForegroundWindow() -eq (Get-DockHwnd) } | Out-Null
            }
        }
    } catch {
        Write-TileLog $at
        throw
    } finally {
        Send-PointerTo ($screenW / 2) ($screenH / 3)
        Stop-Dock $bench $run.Process
    }
}

Start-Process -FilePath (Join-Path $installDir 'uninstall.exe') -ArgumentList '/S' -Wait
$summary = "Windows taskbar tile: $($passed.Count) case(s) passed, $($failures.Count) failed, $($unjudged.Count) judged nothing"
if ($unjudged.Count) { $summary += " ($($unjudged -join '; '))" }
Write-Host $summary
if ($failures.Count) { throw "$($failures.Count) failed:`n$($failures -join "`n")" }
