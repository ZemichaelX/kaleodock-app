# Small Win32 helpers for the CI tests: taskbar auto-hide, work area, the
# dock window and the RunOnce safety net. Dot-source this file.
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
'@

function New-AppBarData {
    $data = New-Object KaleoCi.Native+APPBARDATA
    $data.cbSize = [System.Runtime.InteropServices.Marshal]::SizeOf($data)
    $data.hWnd = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', $null)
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
    $tray = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', $null)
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
    $hwnd = [KaleoCi.Native]::FindWindowW($null, 'Kaleo Dock')
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $rect = New-Object KaleoCi.Native+RECT
    [void][KaleoCi.Native]::GetWindowRect($hwnd, [ref]$rect)
    return $rect
}

function Get-DisplayScale { [KaleoCi.Native]::GetDpiForSystem() / 96.0 }

function Test-RunOnceArmed {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce'
    $value = Get-ItemProperty -Path $key -Name 'KaleoDockTaskbarRestore' -ErrorAction SilentlyContinue
    return $null -ne $value
}
