# What Windows' own (COM) UI Automation sees of the tray on Windows 10's
# kind of shell: the app uses that client (CUIAutomation8), and the
# managed one the other scripts use sees the toolbars only as empty panes.
# Run by windows10-facts.ps1 with Windows PowerShell (powershell.exe),
# which loads the interop assembly TlbImp makes from UIAutomationCore.dll.
# It reads, and invokes the test icon named -Tip once.
param(
    [Parameter(Mandatory)] [string]$OutDir,
    [Parameter(Mandatory)] [string]$Tip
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
    // How many buttons a toolbar has (TB_BUTTONCOUNT).
    public static int Buttons(IntPtr toolbar) { return (int)SendMessageW(toolbar, 0x418, IntPtr.Zero, IntPtr.Zero); }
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
            bool legacy = e.GetCurrentPattern(10018) != null;   // UIA_LegacyIAccessiblePatternId
            lines.Add("  - " + Type(e.CurrentControlType) + " '" + e.CurrentName + "' id '" + e.CurrentAutomationId + "' class '" + e.CurrentClassName
                + "' framework '" + e.CurrentFrameworkId + "' at " + r.left + "," + r.top + " " + (r.right - r.left) + "x" + (r.bottom - r.top)
                + (invoke ? ", invoke" : "") + (legacy ? ", legacy" : "") + (e.CurrentIsOffscreen != 0 ? ", off screen" : ""));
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
Show-Tree $user "the pager's toolbar"
Show-Tree $system "TrayNotifyWnd's own toolbar"
Show-Tree $overflowBar "the overflow window's toolbar"

# The test icon, wherever it is: invoke it once.
foreach ($place in @(@{ Hwnd = $user; What = "in the pager's toolbar" }, @{ Hwnd = $system; What = "in TrayNotifyWnd's own toolbar" }, @{ Hwnd = $overflowBar; What = 'in the overflow window' })) {
    if ($place.Hwnd -eq [IntPtr]::Zero) { continue }
    try { Write-Output "- the test icon $($place.What): $([KaleoCi.TrayUia]::Invoke($place.Hwnd, $Tip))" }
    catch { Write-Output "- the test icon $($place.What): invoke failed: $($_.Exception.Message)" }
}
