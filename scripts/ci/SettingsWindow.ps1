# KD-516: Kaleo's own Settings under the Island and behind the dock, handled
# as a person does it: opened from the dock's menu, dragged by its title bar
# with the mouse, minimised and closed with its own buttons. Loaded by
# island-look.ps1 and dock-over-windows.ps1, after Win32.ps1.
#
# Its drag is Kaleo's own (settings_window/win.rs), so Windows tells of no
# move that begins or ends, and MoveWindow would not try that.
#
# On Auto it has the wallpaper's own tone (KD-449), so nothing would tell the
# look for it from the look for the desktop. With a tone picked by hand
# against the wallpaper something does: on the desktop the texts of the dock
# and the Island have help right behind them, over Settings, which has that
# tone too, they need none.

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;

namespace KaleoCi {
    // What Windows tells of one program's windows: the events the dock's and
    // the Island's watch hear (crates/core/src/win/behind.rs), counted.
    public sealed class OwnEvents {
        delegate void Proc(IntPtr hook, uint kind, IntPtr hwnd, int obj, int child, uint thread, uint time);
        [StructLayout(LayoutKind.Sequential)] struct Message { public IntPtr Hwnd; public uint Kind; public IntPtr W; public IntPtr L; public uint Time; public int X; public int Y; public uint More; }
        [DllImport("user32.dll")] static extern IntPtr SetWinEventHook(uint min, uint max, IntPtr module, Proc proc, uint process, uint thread, uint flags);
        [DllImport("user32.dll")] static extern bool UnhookWinEvent(IntPtr hook);
        [DllImport("user32.dll")] static extern int GetMessageW(out Message message, IntPtr hwnd, uint min, uint max);
        [DllImport("user32.dll")] static extern bool PeekMessageW(out Message message, IntPtr hwnd, uint min, uint max, uint remove);
        [DllImport("user32.dll")] static extern bool PostThreadMessageW(uint thread, uint message, IntPtr w, IntPtr l);
        [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();

        // Heard all the time, and only while Settings or the license window
        // is one of the windows that are followed.
        static readonly uint[][] Always = { new uint[] { 0x0003, 0x0003 }, new uint[] { 0x0016, 0x0017 }, new uint[] { 0x8017, 0x8018 }, new uint[] { 0x000B, 0x000B }, new uint[] { 0x8002, 0x8002 } };
        static readonly uint[][] Followed = { new uint[] { 0x8001, 0x8001 }, new uint[] { 0x8003, 0x8003 }, new uint[] { 0x800B, 0x800B } };

        readonly Proc heard;
        readonly Thread thread;
        readonly ManualResetEvent ready = new ManualResetEvent(false);
        uint id;
        public int AlwaysHeard;
        public int WhileFollowed;
        public int Hooks;

        public OwnEvents(int process) {
            heard = (hook, kind, hwnd, obj, child, by, time) => {
                if (Always.Any(range => kind >= range[0] && kind <= range[1])) Interlocked.Increment(ref AlwaysHeard);
                else Interlocked.Increment(ref WhileFollowed);
            };
            thread = new Thread(() => {
                Message message;
                PeekMessageW(out message, IntPtr.Zero, 0, 0, 0);
                id = GetCurrentThreadId();
                var hooks = Always.Concat(Followed).Select(range => SetWinEventHook(range[0], range[1], IntPtr.Zero, heard, (uint)process, 0, 0)).ToList();
                Hooks = hooks.Count(hook => hook != IntPtr.Zero);
                ready.Set();
                while (GetMessageW(out message, IntPtr.Zero, 0, 0) > 0) { }
                hooks.ForEach(hook => UnhookWinEvent(hook));
            });
            thread.IsBackground = true;
            thread.Start();
            ready.WaitOne();
        }
        public void Stop() { PostThreadMessageW(id, 0x0012, IntPtr.Zero, IntPtr.Zero); thread.Join(5000); }
    }
}
'@

function Get-SettingsWindow { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock settings') }

# $Name: a row of the dock's menu, or a pattern for one whose words change.
function Open-FromDockMenu([string]$Name, [string]$Title) {
    $at = Get-DockEmptyPoint
    [void](Open-ContextMenu $at.X $at.Y)
    $row = @($script:menuItems | Where-Object { $_ -match "^$Name$" })[0]
    if (-not $row) { throw "the dock's menu has no '$Name' ($($script:menuItems -join ' | '))" }
    Invoke-MenuItem $row
    $script:ownWindow = [IntPtr]::Zero
    Wait-Until -TimeoutMs 15000 -What "the window '$Title'" -Condition {
        $script:ownWindow = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title)
        if ($script:ownWindow -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($script:ownWindow)) { return $false }
        # Clipped to nothing until its page has drawn: a click goes past it.
        $r = Get-WindowRect $script:ownWindow
        # Where it was minimised behind the dock its middle can lie under the
        # dock, and a click there is the dock's: a point above the glass then.
        $low = $r.Bottom
        $glass = Get-DockGlassRect
        if ($null -ne $glass -and $glass.Top -gt $r.Top + 40 -and $glass.Top -lt $r.Bottom) { $low = $glass.Top }
        (Get-WindowAtPoint ([int](($r.Left + $r.Right) / 2)) ([int](($r.Top + $low) / 2))) -eq $script:ownWindow
    } | Out-Null
    Start-Sleep -Milliseconds 600
    return $script:ownWindow
}
function Open-Settings { Open-FromDockMenu 'Settings' 'Kaleo Dock settings' }

# Opens Settings and puts it at the screen's upper edge while it still waits
# behind its veil, clipped to nothing: the first opening on a slow PC, where
# the watch has nothing to hear any more once the page has drawn. $true where
# the veil was still there after that.
function Open-SettingsVeiled {
    $at = Get-DockEmptyPoint
    [void](Open-ContextMenu $at.X $at.Y)
    Invoke-MenuItem 'Settings'
    $hwnd = [IntPtr]::Zero
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($hwnd -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($hwnd)) {
        if ($clock.ElapsedMilliseconds -gt 15000) { throw 'Settings did not open within 15 s' }
        Start-Sleep -Milliseconds 2
        $hwnd = Get-SettingsWindow
    }
    $r = Get-WindowRect $hwnd
    [void][KaleoCi.Native]::MoveWindow($hwnd, $r.Left, 0, $r.Right - $r.Left, $r.Bottom - $r.Top, $false)
    $under = { (Get-WindowAtPoint ([int](($r.Left + $r.Right) / 2)) ([int](($r.Bottom - $r.Top) / 2))) -eq $hwnd }
    $veiled = -not (& $under)
    Wait-Until -TimeoutMs 15000 -What 'Settings on the screen' -Condition $under | Out-Null
    return $veiled
}

# Drags Settings until its upper edge is at $Top, by its title bar left of
# the middle, where neither the Island nor a button of its own is.
function Move-SettingsTo([int]$Top) {
    $scale = Get-DisplayScale
    $r = Get-WindowRect (Get-SettingsWindow)
    $x = $r.Left + [int](215 * $scale)
    $y = $r.Top + [int](24 * $scale)
    $by = $Top - $r.Top
    Move-Pointer $x $y
    Start-Sleep -Milliseconds 150
    [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    try {
        Start-Sleep -Milliseconds 80
        $steps = [math]::Max(8, [int]([math]::Abs($by) / 24))
        for ($i = 1; $i -le $steps; $i++) {
            Send-PointerTo $x ($y + [int]($by * $i / $steps))
            Start-Sleep -Milliseconds 20
        }
        # The page tells the app of each move: the last one has to arrive.
        Start-Sleep -Milliseconds 150
    } finally {
        [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
    }
    Start-Sleep -Milliseconds 100
    $now = (Get-WindowRect (Get-SettingsWindow)).Top
    if ([math]::Abs($now - $Top) -gt 4) { throw "the check itself: Settings was dragged to $Top and is at $now" }
}

# 'Minimise' or 'Close', with the mouse. Both take it off the screen.
function Invoke-SettingsButton([string]$Name) {
    $hwnd = Get-SettingsWindow
    $named = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $Name)
    $button = [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindFirst([Windows.Automation.TreeScope]::Descendants, $named)
    if ($null -eq $button) { throw "the check itself: Settings has no button '$Name'" }
    $r = $button.Current.BoundingRectangle
    Send-Click ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2))
    Wait-Until -TimeoutMs 5000 -What "Settings off the screen after '$Name'" -Condition { -not [KaleoCi.Native]::IsWindowVisible($hwnd) } | Out-Null
}

function Close-OwnWindow([string]$Title) {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title)
    if ($hwnd -ne [IntPtr]::Zero) { [void][KaleoCi.Native]::SendMessageW($hwnd, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) }
}

# Whether Settings is dark where it is dragged by, from the screen. The
# pointer has to be elsewhere.
function Test-SettingsDark {
    $scale = Get-DisplayScale
    $r = Get-WindowRect (Get-SettingsWindow)
    $bitmap = Get-ScreenBitmap ($r.Left + [int](215 * $scale)) ($r.Top + [int](12 * $scale)) 24 16
    $all = for ($y = 0; $y -lt 16; $y++) { for ($x = 0; $x -lt 24; $x++) { $c = $bitmap.GetPixel($x, $y); 0.2126 * $c.R + 0.7152 * $c.G + 0.0722 * $c.B } }
    $bitmap.Dispose()
    return @($all | Sort-Object)[192] -lt 128
}
