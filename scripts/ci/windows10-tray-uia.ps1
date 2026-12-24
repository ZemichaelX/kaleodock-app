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
$uia = New-Object Uia.CUIAutomation8Class
$types = @{ 50000 = 'Button'; 50021 = 'ToolBar'; 50033 = 'Pane'; 50011 = 'MenuItem'; 50032 = 'Window'; 50020 = 'Text'; 50026 = 'Group'; 50006 = 'Image' }

function Show-Tree([IntPtr]$Hwnd, [string]$What) {
    if ($Hwnd -eq [IntPtr]::Zero) { Write-Output "- ${What}: no such window"; return }
    $root = $uia.ElementFromHandle($Hwnd)
    $all = $root.FindAll([Uia.TreeScope]::TreeScope_Descendants, $uia.CreateTrueCondition())
    Write-Output "- ${What}: $($all.Length) element(s), toolbar buttons by message: $([KaleoCi.TrayWin]::Buttons($Hwnd))"
    for ($i = 0; $i -lt [Math]::Min($all.Length, 40); $i++) {
        $e = $all.GetElement($i)
        $type = $types[[int]$e.CurrentControlType]; if (-not $type) { $type = $e.CurrentControlType }
        $invoke = $null -ne $e.GetCurrentPattern(10000)     # UIA_InvokePatternId
        $legacy = $null -ne $e.GetCurrentPattern(10018)     # UIA_LegacyIAccessiblePatternId
        $r = $e.CurrentBoundingRectangle
        Write-Output "  - $type '$($e.CurrentName)' id '$($e.CurrentAutomationId)' class '$($e.CurrentClassName)' framework '$($e.CurrentFrameworkId)' at $($r.left),$($r.top) $($r.right - $r.left)x$($r.bottom - $r.top)$(if ($invoke) { ', invoke' })$(if ($legacy) { ', legacy' })$(if ($e.CurrentIsOffscreen) { ', off screen' })"
    }
}

$taskbar = [KaleoCi.TrayWin]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
$notify = [KaleoCi.TrayWin]::FindWindowExW($taskbar, [IntPtr]::Zero, 'TrayNotifyWnd', [NullString]::Value)
$pager = [KaleoCi.TrayWin]::FindWindowExW($notify, [IntPtr]::Zero, 'SysPager', [NullString]::Value)
$user = [KaleoCi.TrayWin]::FindWindowExW($pager, [IntPtr]::Zero, 'ToolbarWindow32', [NullString]::Value)
$system = [KaleoCi.TrayWin]::FindWindowExW($notify, [IntPtr]::Zero, 'ToolbarWindow32', [NullString]::Value)
$overflow = [KaleoCi.TrayWin]::FindWindowW('NotifyIconOverflowWindow', [NullString]::Value)
$overflowBar = [KaleoCi.TrayWin]::FindWindowExW($overflow, [IntPtr]::Zero, 'ToolbarWindow32', [NullString]::Value)
Write-Output "- windows: taskbar $taskbar, TrayNotifyWnd $notify, SysPager $pager, overflow $overflow"
Show-Tree $user 'User Promoted Notification Area'
Show-Tree $system 'System Promoted Notification Area'
Show-Tree $overflowBar "the overflow window's toolbar"

# The test icon, wherever it is: invoke it once.
$named = $uia.CreatePropertyCondition(30005, $Tip)      # UIA_NamePropertyId
foreach ($place in @(@{ Hwnd = $user; What = 'on the taskbar' }, @{ Hwnd = $overflowBar; What = 'in the overflow window' })) {
    if ($place.Hwnd -eq [IntPtr]::Zero) { continue }
    $icon = $uia.ElementFromHandle($place.Hwnd).FindFirst([Uia.TreeScope]::TreeScope_Descendants, $named)
    if ($null -eq $icon) { Write-Output "- the test icon is not $($place.What)"; continue }
    Write-Output "- the test icon is $($place.What)"
    $pattern = $icon.GetCurrentPattern(10000)
    if ($null -eq $pattern) { Write-Output '  - it has no invoke pattern'; continue }
    try {
        ([Uia.IUIAutomationInvokePattern]$pattern).Invoke()
        Write-Output '  - invoked'
    } catch { Write-Output "  - invoke failed: $($_.Exception.Message)" }
}
