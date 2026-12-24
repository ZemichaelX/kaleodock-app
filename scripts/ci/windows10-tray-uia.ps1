# What Windows' own (COM) UI Automation sees of the tray on Windows 10's
# kind of shell: the app uses that client (CUIAutomation8), and the
# managed one the other scripts use sees the toolbars only as empty panes.
# Run by windows10-facts.ps1 with Windows PowerShell (powershell.exe),
# which loads the interop assembly TlbImp makes from UIAutomationCore.dll.
# It reads, and invokes the test icon named -Tip once.
param(
    [Parameter(Mandatory)] [string]$OutDir,
    [Parameter(Mandatory)] [string]$Tip,
    # The test app's log: "click Left" and "click Right" as it hears them.
    [Parameter(Mandatory)] [string]$Log,
    # Only this: the test app was ended without taking its icon away. What
    # makes Explorer drop the icon while the taskbar is hidden?
    [switch]$Ghost
)
$ErrorActionPreference = 'Stop'
$tlbimp = Get-ChildItem "${env:ProgramFiles(x86)}\Microsoft SDKs\Windows" -Recurse -Filter TlbImp.exe -ErrorAction SilentlyContinue |
    Sort-Object FullName -Descending | Select-Object -First 1
if (-not $tlbimp) { Write-Output '- not read: no TlbImp.exe on this image'; exit 0 }
$dll = Join-Path $OutDir 'Interop.UIAutomationClient.dll'
& $tlbimp.FullName "$env:WINDIR\System32\UIAutomationCore.dll" "/out:$dll" /namespace:Uia /silent | Out-Null
if (-not (Test-Path $dll)) { Write-Output '- not read: TlbImp made no assembly'; exit 0 }
Add-Type -Path $dll
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
public static class TrayWin {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls, string title);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr hwnd, uint message, IntPtr wparam, IntPtr lparam);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hwnd, int how);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr hwnd, uint message, IntPtr wparam, IntPtr lparam);
    // A press and release of one mouse button at a point of the window's
    // client area, as messages put in its queue: 0x204/0x205 the right
    // button, 0x201/0x202 the left.
    public static bool Press(IntPtr hwnd, uint down, uint up, int x, int y) {
        IntPtr at = (IntPtr)((y << 16) | (x & 0xFFFF));
        return PostMessageW(hwnd, down, (IntPtr)(down == 0x204 ? 2 : 1), at) && PostMessageW(hwnd, up, IntPtr.Zero, at);
    }
    // WM_CONTEXTMENU in the window's queue, for a point on the screen
    // (or -1, -1: asked for by the keyboard).
    public static bool Context(IntPtr hwnd, int x, int y) {
        IntPtr at = (x < 0) ? (IntPtr)(-1) : (IntPtr)((y << 16) | (x & 0xFFFF));
        return PostMessageW(hwnd, 0x7B, hwnd, at);
    }
    // Makes button `index` the toolbar's hot one (TB_SETHOTITEM), which is
    // the one a menu asked for by the keyboard is for; says which was hot.
    public static int Hot(IntPtr toolbar, int index) { return (int)SendMessageW(toolbar, 0x448, (IntPtr)index, IntPtr.Zero); }
    // A key's down and up in the window's queue.
    public static bool Key(IntPtr hwnd, int key) {
        return PostMessageW(hwnd, 0x100, (IntPtr)key, (IntPtr)1) && PostMessageW(hwnd, 0x101, (IntPtr)key, (IntPtr)unchecked((int)0xC0000001));
    }
    // The mouse moving over a point of the window's client area, as a
    // message in its queue (WM_MOUSEMOVE).
    public static bool Move(IntPtr hwnd, int x, int y) { return PostMessageW(hwnd, 0x200, IntPtr.Zero, (IntPtr)((y << 16) | (x & 0xFFFF))); }
    // A point on the screen, from the window's own corner.
    public static int[] FromCorner(IntPtr hwnd, int x, int y) { RECT window; GetWindowRect(hwnd, out window); return new int[] { x - window.Left, y - window.Top }; }
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr hwnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    // How many buttons a toolbar has (TB_BUTTONCOUNT).
    public static int Buttons(IntPtr toolbar) { return (int)SendMessageW(toolbar, 0x418, IntPtr.Zero, IntPtr.Zero); }
    // A toolbar's measures that come back as plain numbers: its buttons'
    // size (TB_GETBUTTONSIZE), its rows (TB_GETROWS), its padding
    // (TB_GETPADDING), and where it is.
    public static string Measures(IntPtr toolbar) {
        long size = (long)SendMessageW(toolbar, 0x43A, IntPtr.Zero, IntPtr.Zero);
        long rows = (long)SendMessageW(toolbar, 0x428, IntPtr.Zero, IntPtr.Zero);
        long pad = (long)SendMessageW(toolbar, 0x456, IntPtr.Zero, IntPtr.Zero);
        RECT client, window;
        GetClientRect(toolbar, out client);
        GetWindowRect(toolbar, out window);
        return "buttons " + (size & 0xFFFF) + "x" + ((size >> 16) & 0xFFFF) + ", rows " + rows + ", padding " + (pad & 0xFFFF) + "x" + ((pad >> 16) & 0xFFFF)
            + ", client " + client.Right + "x" + client.Bottom + ", window at " + window.Left + "," + window.Top + (IsWindowVisible(toolbar) ? ", shown" : ", not shown");
    }
    // Windows draws the window's client area into `hdc` for us.
    public static bool Print(IntPtr hwnd, IntPtr hdc, uint flags) { return PrintWindow(hwnd, hdc, flags); }
    public static int[] ClientSize(IntPtr hwnd) { RECT client; GetClientRect(hwnd, out client); return new int[] { client.Right, client.Bottom }; }
    // Shift+F10, as the app sends it for a right click.
    public static void ShiftF10() {
        keybd_event(0x10, 0, 0, UIntPtr.Zero); keybd_event(0x79, 0, 0, UIntPtr.Zero);
        keybd_event(0x79, 0, 2, UIntPtr.Zero); keybd_event(0x10, 0, 2, UIntPtr.Zero);
    }
}
}
'@
# The walk is C#: Windows PowerShell can't call a COM interface's methods
# on the objects UI Automation hands back.
Add-Type -ReferencedAssemblies $dll -TypeDefinition @'
using System;
using System.Collections.Generic;
using Uia;
namespace KaleoCi {
public static class TrayUia {
    static readonly CUIAutomation8 uia = new CUIAutomation8();
    static string Type(int id) {
        switch (id) {
            case 50000: return "Button";
            case 50021: return "ToolBar";
            case 50033: return "Pane";
            case 50011: return "MenuItem";
            case 50032: return "Window";
            case 50020: return "Text";
            case 50026: return "Group";
            case 50006: return "Image";
            default: return id.ToString();
        }
    }
    // Every element under a window, 40 at most, as one line each.
    public static string[] Tree(IntPtr hwnd) {
        var lines = new List<string>();
        IUIAutomationElement root = uia.ElementFromHandle(hwnd);
        IUIAutomationElementArray all = root.FindAll(TreeScope.TreeScope_Descendants, uia.CreateTrueCondition());
        lines.Add(all.Length + " element(s)");
        for (int i = 0; i < Math.Min(all.Length, 40); i++) {
            IUIAutomationElement e = all.GetElement(i);
            tagRECT r = e.CurrentBoundingRectangle;
            bool invoke = e.GetCurrentPattern(10000) != null;   // UIA_InvokePatternId
            object old = e.GetCurrentPattern(10018);            // UIA_LegacyIAccessiblePatternId
            bool legacy = old != null;
            string child = legacy ? ", child id " + ((IUIAutomationLegacyIAccessiblePattern)old).CurrentChildId : "";
            lines.Add("  - " + Type(e.CurrentControlType) + " '" + e.CurrentName + "' id '" + e.CurrentAutomationId + "' class '" + e.CurrentClassName
                + "' framework '" + e.CurrentFrameworkId + "' at " + r.left + "," + r.top + " " + (r.right - r.left) + "x" + (r.bottom - r.top)
                + (invoke ? ", invoke" : "") + (legacy ? ", legacy" : "") + child + (e.CurrentIsOffscreen != 0 ? ", off screen" : ""));
        }
        return lines.ToArray();
    }
    // Invokes the element called `name` under a window, and says how it went.
    public static string Invoke(IntPtr hwnd, string name) {
        IUIAutomationElement icon = uia.ElementFromHandle(hwnd).FindFirst(TreeScope.TreeScope_Descendants, uia.CreatePropertyCondition(30005, name));
        if (icon == null) return "not there";
        object pattern = icon.GetCurrentPattern(10000);
        if (pattern == null) return "there, with no invoke pattern";
        ((IUIAutomationInvokePattern)pattern).Invoke();
        return "there, and invoked";
    }
    // UI Automation's own way to ask an element for its context menu.
    public static string Menu(IntPtr hwnd, string name) {
        IUIAutomationElement icon = uia.ElementFromHandle(hwnd).FindFirst(TreeScope.TreeScope_Descendants, uia.CreatePropertyCondition(30005, name));
        if (icon == null) return "not there";
        IUIAutomationElement3 asked = icon as IUIAutomationElement3;
        if (asked == null) return "there, with no such call";
        asked.ShowContextMenu();
        return "there, and asked";
    }
    // Where the element called `name` is among the window's buttons, or -1.
    public static int Index(IntPtr hwnd, string name) {
        IUIAutomationElementArray all = uia.ElementFromHandle(hwnd).FindAll(TreeScope.TreeScope_Descendants, uia.CreatePropertyCondition(30003, 50000));
        for (int i = 0; i < all.Length; i++) if (all.GetElement(i).CurrentName == name) return i;
        return -1;
    }
    // The middle of the element called `name`, on the screen; null if it
    // isn't there.
    public static int[] Middle(IntPtr hwnd, string name) {
        IUIAutomationElement icon = uia.ElementFromHandle(hwnd).FindFirst(TreeScope.TreeScope_Descendants, uia.CreatePropertyCondition(30005, name));
        if (icon == null) return null;
        tagRECT r = icon.CurrentBoundingRectangle;
        return new int[] { (r.left + r.right) / 2, (r.top + r.bottom) / 2 };
    }
    // Puts the keyboard on the element called `name`, as the app does
    // before Shift+F10.
    public static string Focus(IntPtr hwnd, string name) {
        IUIAutomationElement icon = uia.ElementFromHandle(hwnd).FindFirst(TreeScope.TreeScope_Descendants, uia.CreatePropertyCondition(30005, name));
        if (icon == null) return "not there";
        icon.SetFocus();
        return "there, and given the keyboard";
    }
}
}
'@

function Show-Tree([IntPtr]$Hwnd, [string]$What) {
    if ($Hwnd -eq [IntPtr]::Zero) { Write-Output "- ${What}: no such window"; return }
    Write-Output "- ${What}: toolbar buttons by message: $([KaleoCi.TrayWin]::Buttons($Hwnd))"
    try { [KaleoCi.TrayUia]::Tree($Hwnd) | ForEach-Object { Write-Output "  $_" } }
    catch { Write-Output "  - not read: $($_.Exception.Message)" }
}

$taskbar = [KaleoCi.TrayWin]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
$notify = [KaleoCi.TrayWin]::FindWindowExW($taskbar, [IntPtr]::Zero, 'TrayNotifyWnd', [NullString]::Value)
$pager = [KaleoCi.TrayWin]::FindWindowExW($notify, [IntPtr]::Zero, 'SysPager', [NullString]::Value)
$user = [KaleoCi.TrayWin]::FindWindowExW($pager, [IntPtr]::Zero, 'ToolbarWindow32', [NullString]::Value)
$system = [KaleoCi.TrayWin]::FindWindowExW($notify, [IntPtr]::Zero, 'ToolbarWindow32', [NullString]::Value)
$overflow = [KaleoCi.TrayWin]::FindWindowW('NotifyIconOverflowWindow', [NullString]::Value)
$overflowBar = [KaleoCi.TrayWin]::FindWindowExW($overflow, [IntPtr]::Zero, 'ToolbarWindow32', [NullString]::Value)
Write-Output "- windows: taskbar $taskbar, TrayNotifyWnd $notify, SysPager $pager, overflow $overflow"
if ($Ghost) {
    $all = @(@{ Hwnd = $user; Name = 'pager' }, @{ Hwnd = $system; Name = 'tray-own' }, @{ Hwnd = $overflowBar; Name = 'overflow' })
    $where = $null
    foreach ($bar in $all) {
        if ($bar.Hwnd -ne [IntPtr]::Zero -and [KaleoCi.TrayUia]::Index($bar.Hwnd, $Tip) -ge 0) { $where = $bar }
    }
    if ($null -eq $where) { Write-Output '- the ended app''s icon is in none of the toolbars: Explorer dropped it by itself'; exit 0 }
    $count = { [KaleoCi.TrayWin]::Buttons($where.Hwnd) }
    $there = { [KaleoCi.TrayUia]::Index($where.Hwnd, $Tip) -ge 0 }
    Write-Output "- the ended app's icon is still in $($where.Name) ($(& $count) button(s))"
    [void][KaleoCi.TrayWin]::ShowWindow($taskbar, 0)      # SW_HIDE
    try {
        Start-Sleep -Seconds 3
        Write-Output "- hidden, 3 s later: still there: $(& $there)"
        if (& $there) {
            $index = [KaleoCi.TrayUia]::Index($where.Hwnd, $Tip)
            [void][KaleoCi.TrayWin]::Hot($where.Hwnd, $index)
            Start-Sleep -Seconds 2
            Write-Output "- hidden, made the toolbar's hot item: still there: $(& $there)"
        }
        if (& $there) {
            $middle = [KaleoCi.TrayUia]::Middle($where.Hwnd, $Tip)
            $at = [KaleoCi.TrayWin]::FromCorner($where.Hwnd, $middle[0], $middle[1])
            [void][KaleoCi.TrayWin]::Move($where.Hwnd, $at[0], $at[1])
            Start-Sleep -Seconds 2
            Write-Output "- hidden, a mouse-move message at $($at[0]),$($at[1]): still there: $(& $there)"
        }
        if (& $there) {
            $index = [KaleoCi.TrayUia]::Index($where.Hwnd, $Tip)
            [void][KaleoCi.TrayWin]::Hot($where.Hwnd, $index)
            [void][KaleoCi.TrayWin]::Context($where.Hwnd, -1, -1)
            Start-Sleep -Seconds 2
            Write-Output "- hidden, asked for its menu through the hot item: still there: $(& $there)"
        }
        if (& $there) {
            try { $said = [KaleoCi.TrayUia]::Invoke($where.Hwnd, $Tip) } catch { $said = "failed: $($_.Exception.Message)" }
            Start-Sleep -Seconds 2
            Write-Output "- hidden, invoked ($said): still there: $(& $there)"
        }
    } finally {
        [void][KaleoCi.TrayWin]::ShowWindow($taskbar, 4)  # SW_SHOWNOACTIVATE
    }
    Start-Sleep -Seconds 1
    if (& $there) {
        $middle = [KaleoCi.TrayUia]::Middle($where.Hwnd, $Tip)
        $at = [KaleoCi.TrayWin]::FromCorner($where.Hwnd, $middle[0], $middle[1])
        [void][KaleoCi.TrayWin]::Move($where.Hwnd, $at[0], $at[1])
        Start-Sleep -Seconds 2
        Write-Output "- shown, a mouse-move message at $($at[0]),$($at[1]): still there: $(& $there)"
    }
    Write-Output "- at the end: still there: $(& $there), $(& $count) button(s) in $($where.Name)"
    exit 0
}
Show-Tree $user "the pager's toolbar"
Show-Tree $system "TrayNotifyWnd's own toolbar"
Show-Tree $overflowBar "the overflow window's toolbar"

# The test icon, wherever it is: invoke it once.
foreach ($place in @(@{ Hwnd = $user; What = "in the pager's toolbar" }, @{ Hwnd = $system; What = "in TrayNotifyWnd's own toolbar" }, @{ Hwnd = $overflowBar; What = 'in the overflow window' })) {
    if ($place.Hwnd -eq [IntPtr]::Zero) { continue }
    try { Write-Output "- the test icon $($place.What): $([KaleoCi.TrayUia]::Invoke($place.Hwnd, $Tip))" }
    catch { Write-Output "- the test icon $($place.What): invoke failed: $($_.Exception.Message)" }
}

# The same with the taskbar hidden the way Kaleo hides it (SW_HIDE): do
# the icons still have a place, does a click still arrive, does the
# keyboard route to a right click work, and does Windows still draw the
# toolbars for us, which is where an icon's picture can come from.
function Get-Heard { @(Get-Content $Log -ErrorAction SilentlyContinue | Where-Object { $_ -like 'click*' }) }
Add-Type -AssemblyName System.Drawing
# The toolbar as Windows draws it for us (PrintWindow), as a PNG in the
# log, with how many different colours it has: 1 is a blank.
function Show-Picture([IntPtr]$Hwnd, [string]$Name) {
    if ($Hwnd -eq [IntPtr]::Zero) { return }
    foreach ($flags in 0, 2) {
        try {
            $size = [KaleoCi.TrayWin]::ClientSize($Hwnd)
            $w = [Math]::Max($size[0], 1); $h = [Math]::Max($size[1], 1)
            $bitmap = New-Object Drawing.Bitmap $w, $h
            $graphics = [Drawing.Graphics]::FromImage($bitmap)
            $hdc = $graphics.GetHdc()
            $drawn = [KaleoCi.TrayWin]::Print($Hwnd, $hdc, $flags)
            $graphics.ReleaseHdc($hdc); $graphics.Dispose()
            $colours = @{}
            for ($y = 0; $y -lt $h; $y += 2) { for ($x = 0; $x -lt $w; $x += 2) { $colours[$bitmap.GetPixel($x, $y).ToArgb()] = 1 } }
            $stream = New-Object IO.MemoryStream
            $bitmap.Save($stream, [Drawing.Imaging.ImageFormat]::Png); $bitmap.Dispose()
            $data = [Convert]::ToBase64String($stream.ToArray())
            Write-Output "- picture of $Name, flags ${flags}: $(if ($drawn) { 'drawn' } else { 'refused' }), ${w}x$h, $($colours.Count) colour(s)"
            $parts = [Math]::Ceiling($data.Length / 4000)
            for ($i = 0; $i -lt $parts; $i++) {
                Write-Output "KALEO_SHOT $Name-flags$flags $($i + 1)/$parts $($data.Substring($i * 4000, [Math]::Min(4000, $data.Length - $i * 4000)))"
            }
        } catch { Write-Output "- picture of $Name, flags ${flags}: not made: $($_.Exception.Message)" }
    }
}
$bars = @(@{ Hwnd = $user; Name = 'pager' }, @{ Hwnd = $system; Name = 'tray-own' }, @{ Hwnd = $overflowBar; Name = 'overflow' })
foreach ($bar in $bars) { if ($bar.Hwnd -ne [IntPtr]::Zero) { Write-Output "- $($bar.Name), taskbar shown: $([KaleoCi.TrayWin]::Measures($bar.Hwnd))" } }
[void][KaleoCi.TrayWin]::ShowWindow($taskbar, 0)      # SW_HIDE
try {
    Start-Sleep -Milliseconds 800
    Write-Output "- the taskbar is hidden: $(-not [KaleoCi.TrayWin]::IsWindowVisible($taskbar))"
    foreach ($bar in $bars) { if ($bar.Hwnd -ne [IntPtr]::Zero) { Write-Output "- $($bar.Name), taskbar hidden: $([KaleoCi.TrayWin]::Measures($bar.Hwnd))" } }
    Show-Tree $system "TrayNotifyWnd's own toolbar, taskbar hidden"
    Show-Tree $user "the pager's toolbar, taskbar hidden"
    $before = (Get-Heard).Count
    foreach ($bar in $bars) {
        if ($bar.Hwnd -eq [IntPtr]::Zero) { continue }
        try { Write-Output "- hidden, a left click on the test icon in $($bar.Name): $([KaleoCi.TrayUia]::Invoke($bar.Hwnd, $Tip))" }
        catch { Write-Output "- hidden, a left click in $($bar.Name) failed: $($_.Exception.Message)" }
    }
    Start-Sleep -Seconds 2
    Write-Output "- hidden, the test app heard since: $(((Get-Heard) | Select-Object -Skip $before) -join ', ')"
    $before = (Get-Heard).Count
    foreach ($bar in $bars) {
        if ($bar.Hwnd -eq [IntPtr]::Zero) { continue }
        try {
            $focus = [KaleoCi.TrayUia]::Focus($bar.Hwnd, $Tip)
            Write-Output "- hidden, the keyboard on the test icon in $($bar.Name): $focus"
            if ($focus -like 'there*') { Start-Sleep -Milliseconds 300; [KaleoCi.TrayWin]::ShiftF10(); Start-Sleep -Seconds 2 }
        } catch { Write-Output "- hidden, the keyboard in $($bar.Name) failed: $($_.Exception.Message)" }
    }
    Write-Output "- hidden, after Shift+F10 the test app heard: $(((Get-Heard) | Select-Object -Skip $before) -join ', ')"
    foreach ($bar in $bars) { Show-Picture $bar.Hwnd "hidden-$($bar.Name)" }
    # A right click as mouse messages put in the toolbar's queue, at the
    # icon's place: the toolbar is Explorer's, and it tells the icon's app.
    foreach ($bar in $bars) {
        if ($bar.Hwnd -eq [IntPtr]::Zero) { continue }
        $middle = [KaleoCi.TrayUia]::Middle($bar.Hwnd, $Tip)
        if ($null -eq $middle) { continue }
        $at = [KaleoCi.TrayWin]::FromCorner($bar.Hwnd, $middle[0], $middle[1])
        $before = (Get-Heard).Count
        try { $asked = [KaleoCi.TrayUia]::Menu($bar.Hwnd, $Tip) } catch { $asked = "failed: $($_.Exception.Message)" }
        Start-Sleep -Seconds 2
        Write-Output "- hidden, UI Automation's ShowContextMenu on the test icon in $($bar.Name) ($asked): the test app heard $(((Get-Heard) | Select-Object -Skip $before) -join ', ')"
        foreach ($point in @(@($middle[0], $middle[1]), @(-1, -1))) {
            $before = (Get-Heard).Count
            $sent = [KaleoCi.TrayWin]::Context($bar.Hwnd, $point[0], $point[1])
            Start-Sleep -Seconds 2
            Write-Output "- hidden, WM_CONTEXTMENU to $($bar.Name) for $($point[0]),$($point[1]) (sent: $sent): the test app heard $(((Get-Heard) | Select-Object -Skip $before) -join ', ')"
        }
        $index = [KaleoCi.TrayUia]::Index($bar.Hwnd, $Tip)
        foreach ($way in 'menu message', 'menu key', 'space key') {
            $before = (Get-Heard).Count
            $was = [KaleoCi.TrayWin]::Hot($bar.Hwnd, $index)
            $sent = switch ($way) {
                'menu message' { [KaleoCi.TrayWin]::Context($bar.Hwnd, -1, -1) }
                'menu key' { [KaleoCi.TrayWin]::Key($bar.Hwnd, 0x5D) }      # VK_APPS
                'space key' { [KaleoCi.TrayWin]::Key($bar.Hwnd, 0x20) }     # VK_SPACE
            }
            Start-Sleep -Seconds 2
            Write-Output "- hidden, button $index made hot in $($bar.Name) (hot before: $was), then the $way (sent: $sent): the test app heard $(((Get-Heard) | Select-Object -Skip $before) -join ', ')"
        }
        $before = (Get-Heard).Count
        $sent = [KaleoCi.TrayWin]::Press($bar.Hwnd, 0x204, 0x205, $at[0], $at[1])
        Start-Sleep -Seconds 2
        Write-Output "- hidden, right button messages to $($bar.Name) at $($at[0]),$($at[1]) (sent: $sent): the test app heard $(((Get-Heard) | Select-Object -Skip $before) -join ', ')"
        $before = (Get-Heard).Count
        $sent = [KaleoCi.TrayWin]::Press($bar.Hwnd, 0x201, 0x202, $at[0], $at[1])
        Start-Sleep -Seconds 2
        Write-Output "- hidden, left button messages to $($bar.Name) at $($at[0]),$($at[1]) (sent: $sent): the test app heard $(((Get-Heard) | Select-Object -Skip $before) -join ', ')"
    }
} finally {
    [void][KaleoCi.TrayWin]::ShowWindow($taskbar, 4)  # SW_SHOWNOACTIVATE
}

# And with the taskbar shown again, to tell "never works" from "not while
# hidden".
Start-Sleep -Milliseconds 800
foreach ($bar in $bars) {
    if ($bar.Hwnd -eq [IntPtr]::Zero) { continue }
    $middle = [KaleoCi.TrayUia]::Middle($bar.Hwnd, $Tip)
    if ($null -eq $middle) { continue }
    $at = [KaleoCi.TrayWin]::FromCorner($bar.Hwnd, $middle[0], $middle[1])
    $index = [KaleoCi.TrayUia]::Index($bar.Hwnd, $Tip)
    foreach ($way in 'menu message', 'menu key') {
        $before = (Get-Heard).Count
        $was = [KaleoCi.TrayWin]::Hot($bar.Hwnd, $index)
        $sent = if ($way -eq 'menu message') { [KaleoCi.TrayWin]::Context($bar.Hwnd, -1, -1) } else { [KaleoCi.TrayWin]::Key($bar.Hwnd, 0x5D) }
        Start-Sleep -Seconds 2
        Write-Output "- shown, button $index made hot in $($bar.Name) (hot before: $was), then the $way (sent: $sent): the test app heard $(((Get-Heard) | Select-Object -Skip $before) -join ', ')"
    }
    $before = (Get-Heard).Count
    $sent = [KaleoCi.TrayWin]::Context($bar.Hwnd, $middle[0], $middle[1])
    Start-Sleep -Seconds 2
    Write-Output "- shown, WM_CONTEXTMENU to $($bar.Name) for $($middle[0]),$($middle[1]) (sent: $sent): the test app heard $(((Get-Heard) | Select-Object -Skip $before) -join ', ')"
    $before = (Get-Heard).Count
    try { $asked = [KaleoCi.TrayUia]::Menu($bar.Hwnd, $Tip) } catch { $asked = "failed: $($_.Exception.Message)" }
    Start-Sleep -Seconds 2
    Write-Output "- shown, UI Automation's ShowContextMenu in $($bar.Name) ($asked): the test app heard $(((Get-Heard) | Select-Object -Skip $before) -join ', ')"
    $before = (Get-Heard).Count
    $sent = [KaleoCi.TrayWin]::Press($bar.Hwnd, 0x204, 0x205, $at[0], $at[1])
    Start-Sleep -Seconds 2
    Write-Output "- shown, right button messages to $($bar.Name) at $($at[0]),$($at[1]) (sent: $sent): the test app heard $(((Get-Heard) | Select-Object -Skip $before) -join ', ')"
    $before = (Get-Heard).Count
    try {
        $focus = [KaleoCi.TrayUia]::Focus($bar.Hwnd, $Tip)
        if ($focus -like 'there*') { Start-Sleep -Milliseconds 300; [KaleoCi.TrayWin]::ShiftF10(); Start-Sleep -Seconds 2 }
    } catch { $focus = "failed: $($_.Exception.Message)" }
    Write-Output "- shown, the keyboard on the icon in $($bar.Name) ($focus) and Shift+F10: the test app heard $(((Get-Heard) | Select-Object -Skip $before) -join ', ')"
}
