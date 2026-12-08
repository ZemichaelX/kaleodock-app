# Small Win32 helpers for the CI tests: taskbar auto-hide, work area, the
# dock and shadow windows, display resolution and scale, and the RunOnce
# safety net. Dot-source this file.
Add-Type -Namespace KaleoCi -Name Native -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)]
public struct RECT { public int Left, Top, Right, Bottom; }
[StructLayout(LayoutKind.Sequential)]
public struct APPBARDATA {
  public int cbSize; public System.IntPtr hWnd; public uint uCallbackMessage;
  public uint uEdge; public RECT rc; public System.IntPtr lParam;
}
[DllImport("shell32.dll")] public static extern System.UIntPtr SHAppBarMessage(uint msg, ref APPBARDATA data);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowW(string cls, string name);
[DllImport("user32.dll")] public static extern bool SystemParametersInfoW(uint action, uint param, ref RECT rect, uint flags);
[DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern bool GetWindowRect(System.IntPtr hwnd, out RECT rect);
[DllImport("user32.dll")] public static extern uint GetDpiForSystem();
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern uint GetDpiForWindow(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(System.IntPtr value);
[DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] public static extern bool SpiInt(uint action, int param, ref int value, uint flags);
[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr hwnd, int cmd);
[DllImport("user32.dll")] public static extern System.IntPtr WindowFromPoint(POINT point);
[DllImport("user32.dll")] public static extern System.IntPtr GetAncestor(System.IntPtr hwnd, uint flags);
[DllImport("user32.dll")] public static extern System.IntPtr MonitorFromWindow(System.IntPtr hwnd, uint flags);
[DllImport("user32.dll")] public static extern bool GetMonitorInfoW(System.IntPtr monitor, ref MONITORINFO info);
[DllImport("user32.dll")] public static extern int GetWindowLongW(System.IntPtr hwnd, int index);
[DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(System.IntPtr hwnd, int attr, out RECT rect, int size);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool EnumDisplaySettingsW(string device, int mode, ref DEVMODE dm);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int ChangeDisplaySettingsW(ref DEVMODE dm, int flags);
[StructLayout(LayoutKind.Sequential)]
public struct POINT { public int X, Y; }
[StructLayout(LayoutKind.Sequential)]
public struct MONITORINFO { public int cbSize; public RECT rcMonitor; public RECT rcWork; public uint dwFlags; }
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
public struct DEVMODE {
  [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmDeviceName;
  public short dmSpecVersion, dmDriverVersion, dmSize, dmDriverExtra; public int dmFields;
  public int dmPositionX, dmPositionY, dmDisplayOrientation, dmDisplayFixedOutput;
  public short dmColor, dmDuplex, dmYResolution, dmTTOption, dmCollate;
  [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmFormName;
  public short dmLogPixels; public int dmBitsPerPel, dmPelsWidth, dmPelsHeight, dmDisplayFlags, dmDisplayFrequency;
  public int dmICMMethod, dmICMIntent, dmMediaType, dmDitherType, dmReserved1, dmReserved2, dmPanningWidth, dmPanningHeight;
}
'@

# PowerShell turns $null into "" when it passes a string to .NET, and
# FindWindowW("") matches only empty names: pass [NullString]::Value for "any".

# Work in physical pixels at every display scale: per-monitor DPI aware (v2).
# Without this, Windows scales the coordinates this script reads above 100%.
[void][KaleoCi.Native]::SetProcessDpiAwarenessContext([IntPtr]::new(-4))

function New-AppBarData {
    $data = New-Object KaleoCi.Native+APPBARDATA
    $data.cbSize = [System.Runtime.InteropServices.Marshal]::SizeOf($data)
    $data.hWnd = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
    return $data
}

function Set-TaskbarAutoHide([bool]$On) {
    $data = New-AppBarData
    $data.lParam = [System.IntPtr]::new($(if ($On) { 1 } else { 2 }))
    [void][KaleoCi.Native]::SHAppBarMessage(10, [ref]$data) # ABM_SETSTATE
}

function Get-TaskbarAutoHide {
    $data = New-AppBarData
    $state = [KaleoCi.Native]::SHAppBarMessage(4, [ref]$data) # ABM_GETSTATE
    return ($state.ToUInt64() -band 1) -eq 1
}

function Test-TaskbarVisible {
    $tray = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
    return $tray -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($tray)
}

function Get-WorkArea {
    $rect = New-Object KaleoCi.Native+RECT
    [void][KaleoCi.Native]::SystemParametersInfoW(0x30, 0, [ref]$rect, 0) # SPI_GETWORKAREA
    return [pscustomobject]@{
        Bottom = $rect.Bottom
        ScreenHeight = [KaleoCi.Native]::GetSystemMetrics(1) # SM_CYSCREEN
    }
}

# The dock window's rectangle in physical pixels, or $null if it isn't open.
function Get-DockWindowRect {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $rect = New-Object KaleoCi.Native+RECT
    [void][KaleoCi.Native]::GetWindowRect($hwnd, [ref]$rect)
    return $rect
}

function Get-DisplayScale { [KaleoCi.Native]::GetDpiForSystem() / 96.0 }

function Get-WindowRect([IntPtr]$Hwnd) {
    $rect = New-Object KaleoCi.Native+RECT
    [void][KaleoCi.Native]::GetWindowRect($Hwnd, [ref]$rect)
    return $rect
}

# The visible frame of a top-level window (without the invisible resize
# borders Windows adds around it).
function Get-FrameBounds([IntPtr]$Hwnd) {
    $rect = New-Object KaleoCi.Native+RECT
    [void][KaleoCi.Native]::DwmGetWindowAttribute($Hwnd, 9, [ref]$rect, 16) # DWMWA_EXTENDED_FRAME_BOUNDS
    return $rect
}

function Get-MonitorRect([IntPtr]$Hwnd) {
    $info = New-Object KaleoCi.Native+MONITORINFO
    $info.cbSize = [System.Runtime.InteropServices.Marshal]::SizeOf($info)
    $monitor = [KaleoCi.Native]::MonitorFromWindow($Hwnd, 1) # MONITOR_DEFAULTTOPRIMARY
    [void][KaleoCi.Native]::GetMonitorInfoW($monitor, [ref]$info)
    return $info.rcMonitor
}

# The top-level window a click at (x, y) would reach.
function Get-WindowAtPoint([int]$X, [int]$Y) {
    $point = New-Object KaleoCi.Native+POINT
    $point.X = $X; $point.Y = $Y
    return [KaleoCi.Native]::GetAncestor([KaleoCi.Native]::WindowFromPoint($point), 2) # GA_ROOT
}

function Get-DisplayResolution {
    $dm = New-Object KaleoCi.Native+DEVMODE
    $dm.dmSize = [System.Runtime.InteropServices.Marshal]::SizeOf($dm)
    [void][KaleoCi.Native]::EnumDisplaySettingsW([NullString]::Value, -1, [ref]$dm) # ENUM_CURRENT_SETTINGS
    return [pscustomobject]@{ Width = $dm.dmPelsWidth; Height = $dm.dmPelsHeight }
}

function Set-DisplayResolution([int]$Width, [int]$Height) {
    $dm = New-Object KaleoCi.Native+DEVMODE
    $dm.dmSize = [System.Runtime.InteropServices.Marshal]::SizeOf($dm)
    [void][KaleoCi.Native]::EnumDisplaySettingsW([NullString]::Value, -1, [ref]$dm) # ENUM_CURRENT_SETTINGS
    $dm.dmPelsWidth = $Width
    $dm.dmPelsHeight = $Height
    $dm.dmFields = 0x80000 -bor 0x100000 # DM_PELSWIDTH | DM_PELSHEIGHT
    return [KaleoCi.Native]::ChangeDisplaySettingsW([ref]$dm, 0) # 0 = DISP_CHANGE_SUCCESSFUL
}

# Display scale of the primary monitor, as Settings > Display sets it. The
# undocumented SPI value counts steps from the recommended scale.
$script:ScaleSteps = @(100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500)
function Set-DisplayScale([int]$Percent) {
    $current = 0
    [void][KaleoCi.Native]::SpiInt(0x9E, 0, [ref]$current, 1) # SPI_GETLOGICALDPIOVERRIDE
    $recommended = -$current
    $target = [array]::IndexOf($script:ScaleSteps, $Percent)
    $unused = 0
    [void][KaleoCi.Native]::SpiInt(0x9F, $target - $recommended, [ref]$unused, 1) # SPI_SETLOGICALDPIOVERRIDE
}

function Get-ShadowWindow { [KaleoCi.Native]::FindWindowW('KaleoDockShadow', [NullString]::Value) }

function Test-RunOnceArmed {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce'
    $value = Get-ItemProperty -Path $key -Name 'KaleoDockTaskbarRestore' -ErrorAction SilentlyContinue
    return $null -ne $value
}
