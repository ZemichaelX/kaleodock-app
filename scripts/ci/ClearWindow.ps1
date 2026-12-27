# A window that is clear but for a dark bar along its lower edge, as a
# desktop gadget or a recorder's controls are: smaller than the screen, each
# pixel with an alpha of its own, no button on the taskbar, over other
# windows. It takes no keyboard and never comes to the front. Used by
# island-look.ps1. Runs in its own process (-Sta); end it with Stop-Process.
param([Parameter(Mandatory)] [string]$Box, [string]$Title = 'Kaleo CI clear window')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase
Add-Type -Namespace KaleoClear -Name Native -MemberDefinition '[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool SetWindowPos(System.IntPtr hwnd, System.IntPtr after, int x, int y, int cx, int cy, uint flags); [System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(System.IntPtr value);'
# Per-monitor aware before the first window, as ColourWindow.ps1 is.
[void][KaleoClear.Native]::SetProcessDpiAwarenessContext([IntPtr]::new(-4))
$left, $top, $width, $height = $Box -split ',' | ForEach-Object { [int]$_ }
$window = [Windows.Window]@{
    Title = $Title; WindowStyle = 'None'; ResizeMode = 'NoResize'; AllowsTransparency = $true
    Background = [Windows.Media.Brushes]::Transparent; ShowInTaskbar = $false; ShowActivated = $false; Topmost = $true
    WindowStartupLocation = 'Manual'; Left = 0; Top = 0; Width = 200; Height = 200
}
$window.Content = [Windows.Controls.Border]@{
    Height = 40; VerticalAlignment = 'Bottom'
    Background = [Windows.Media.SolidColorBrush]::new([Windows.Media.Color]::FromRgb(32, 34, 40))
}
# In physical pixels, whatever the scale. 0x14: no change of order, no
# activation.
$window.add_SourceInitialized({
        $hwnd = [Windows.Interop.WindowInteropHelper]::new($window).Handle
        [void][KaleoClear.Native]::SetWindowPos($hwnd, [IntPtr]::Zero, $left, $top, $width, $height, 0x14)
    })
[void][Windows.Application]::new().Run($window)
