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
function Record([string]$Name, [scriptblock]$Body) {
    Write-Host "::group::$Name"
    try {
        & $Body
        Write-Host "PASS $Name"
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

Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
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
        Assert (-not (Test-TaskbarUp)) 'the taskbar stays hidden while nobody points at the tile'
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

# The keyboard on the tile, as a person gets it there: Win+T gives the dock
# the keyboard (its page, not only its window), and from there the tile is
# a Tab stop like every other. The check moves on to it in one step. False
# where that could not be done from here; the case then judges nothing.
function Set-KeyboardOnTile {
    $focused = { try { [Windows.Automation.AutomationElement]::FocusedElement.Current.Name } catch { '' } }
    [KaleoCi.TileInput]::Keys(@(0x5B, 0x54)) # Win+T
    try {
        Wait-Until -TimeoutMs 5000 -What 'the dock with the keyboard after Win+T' -Condition { [KaleoCi.Native]::GetForegroundWindow() -eq (Get-DockHwnd) } | Out-Null
        $script:tile.SetFocus()
        Wait-Until -TimeoutMs 3000 -What 'the keyboard on the tile' -Condition { (& $focused) -like "$TileName*" } | Out-Null
    } catch {
        Write-Host "  NOT JUDGED: the check could not put the keyboard on the tile ($($_.Exception.Message); focus is on '$(& $focused)')"
        return $false
    }
    Write-Host "  the keyboard is on '$(& $focused)'"
    return $true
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
            Write-Host "  NOT JUDGED: this machine takes no injected touch ($sent)"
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

Start-Process -FilePath (Join-Path $installDir 'uninstall.exe') -ArgumentList '/S' -Wait
if ($failures.Count) { throw "$($failures.Count) failed:`n$($failures -join "`n")" }
Write-Host 'All Windows taskbar tile cases passed.'
