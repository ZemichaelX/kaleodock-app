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
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowExW(System.IntPtr parent, System.IntPtr after, string cls, string name);
[DllImport("user32.dll")] public static extern bool SystemParametersInfoW(uint action, uint param, ref RECT rect, uint flags);
[DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern bool IsIconic(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern bool GetWindowRect(System.IntPtr hwnd, out RECT rect);
[DllImport("user32.dll")] public static extern int GetWindowRgnBox(System.IntPtr hwnd, out RECT box);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(System.IntPtr hwnd, System.Text.StringBuilder text, int max);
[DllImport("user32.dll")] public static extern uint GetDpiForSystem();
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern uint GetDpiForWindow(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(System.IntPtr value);
[DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] public static extern bool SpiInt(uint action, int param, ref int value, uint flags);
[DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] public static extern bool SpiSet(uint action, uint param, System.IntPtr value, uint flags);
[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr hwnd, int cmd);
[DllImport("user32.dll")] public static extern System.IntPtr WindowFromPoint(POINT point);
[DllImport("user32.dll")] public static extern System.IntPtr GetAncestor(System.IntPtr hwnd, uint flags);
[DllImport("user32.dll")] public static extern System.IntPtr MonitorFromWindow(System.IntPtr hwnd, uint flags);
[DllImport("user32.dll")] public static extern bool GetMonitorInfoW(System.IntPtr monitor, ref MONITORINFO info);
[DllImport("user32.dll")] public static extern int GetWindowLongW(System.IntPtr hwnd, int index);
[DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(System.IntPtr hwnd, int attr, out RECT rect, int size);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool EnumDisplaySettingsW(string device, int mode, ref DEVMODE dm);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int ChangeDisplaySettingsW(ref DEVMODE dm, int flags);
[DllImport("user32.dll")] public static extern System.IntPtr SendMessageW(System.IntPtr hwnd, uint msg, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll")] public static extern int GetMenuItemCount(System.IntPtr menu);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetMenuStringW(System.IntPtr menu, uint item, System.Text.StringBuilder text, int max, uint flags);
[DllImport("user32.dll")] public static extern bool MoveWindow(System.IntPtr hwnd, int x, int y, int width, int height, bool repaint);
[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern bool GetMenuItemRect(System.IntPtr hwnd, System.IntPtr menu, uint item, [Out] int[] rect);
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

# What the Settings app does: change it in Explorer and save it where
# Windows keeps it (StuckRects3, byte 8, bit 0).
function Set-UserAutoHide([bool]$On) {
    Set-TaskbarAutoHide $On
    Set-SavedAutoHide $On
}

$script:StuckRects = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3'

# Auto-hide as Windows saved it, or $null if the value isn't there.
function Get-SavedAutoHide {
    $value = Get-ItemProperty -Path $script:StuckRects -Name Settings -ErrorAction SilentlyContinue
    if ($null -eq $value -or $value.Settings.Length -le 8) { return $null }
    return ($value.Settings[8] -band 1) -eq 1
}

function Set-SavedAutoHide([bool]$On) {
    $value = Get-ItemProperty -Path $script:StuckRects -Name Settings -ErrorAction SilentlyContinue
    if ($null -eq $value -or $value.Settings.Length -le 8) { return }
    $bytes = [byte[]]$value.Settings
    if ($On) { $bytes[8] = $bytes[8] -bor 1 } else { $bytes[8] = $bytes[8] -band 0xFE }
    Set-ItemProperty -Path $script:StuckRects -Name Settings -Value $bytes -Type Binary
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
        Left = $rect.Left; Top = $rect.Top; Right = $rect.Right
        Bottom = $rect.Bottom
        ScreenHeight = [KaleoCi.Native]::GetSystemMetrics(1) # SM_CYSCREEN
    }
}

# The part of the dock window on screen, in physical pixels, or $null if
# it isn't open. The window always keeps room above the glass for
# magnified icons, clipped away (its region) but for the icons magnified
# now: with none magnified this is the glass and the gap between it and
# the screen's edge, which belong to the window too (Get-DockGlassRect is
# the glass alone), and a bottom dock's top is the glass's top. With icons
# magnified its top is the tallest one's; during
# a drag, or while the dock moves, it is the whole window.
function Get-DockWindowRect {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $rect = New-Object KaleoCi.Native+RECT
    [void][KaleoCi.Native]::GetWindowRect($hwnd, [ref]$rect)
    $box = New-Object KaleoCi.Native+RECT
    # SIMPLEREGION (2) or COMPLEXREGION (3): a clip is set.
    if ([KaleoCi.Native]::GetWindowRgnBox($hwnd, [ref]$box) -ge 2) {
        $clipped = New-Object KaleoCi.Native+RECT
        $clipped.Left = $rect.Left + $box.Left
        $clipped.Top = $rect.Top + $box.Top
        $clipped.Right = $rect.Left + $box.Right
        $clipped.Bottom = $rect.Top + $box.Bottom
        return $clipped
    }
    return $rect
}

# The whole dock window, its room for magnified icons included.
function Get-DockWindowFrame { Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')) }

# The dock's glass as its page lays it out (the nav with id "dock-glass",
# which UI Automation names by that id), in physical pixels rounded to
# whole ones, or $null if it isn't found.
function Get-DockGlassRect {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $root = [Windows.Automation.AutomationElement]::FromHandle($hwnd)
    $id = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::AutomationIdProperty, 'dock-glass')
    $glass = $root.FindFirst([Windows.Automation.TreeScope]::Descendants, $id)
    if ($null -eq $glass) { return $null }
    $r = $glass.Current.BoundingRectangle
    return [pscustomobject]@{
        Left = [int][math]::Round($r.Left); Top = [int][math]::Round($r.Top)
        Right = [int][math]::Round($r.Right); Bottom = [int][math]::Round($r.Bottom)
    }
}

function Get-DisplayScale { [KaleoCi.Native]::GetDpiForSystem() / 96.0 }

Add-Type -Namespace KaleoCi -Name Layers -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)]
public struct RECT { public int Left, Top, Right, Bottom; }
[StructLayout(LayoutKind.Sequential)]
public struct POINT { public int X, Y; }
[DllImport("user32.dll")] public static extern bool GetClientRect(System.IntPtr hwnd, out RECT rect);
[DllImport("user32.dll")] public static extern bool ClientToScreen(System.IntPtr hwnd, ref POINT point);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(System.IntPtr hwnd, System.Text.StringBuilder name, int max);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr hwnd, out uint processId);
'@

# Where a window's own pixels are: its rectangle, its client area (origin
# and size) and, inside it, every child window's rectangle with its class
# (WebView2's host and renderer windows). One line, for the log.
function Get-WindowLayers([IntPtr]$Hwnd) {
    $parts = [Collections.Generic.List[string]]::new()
    $describe = {
        param([IntPtr]$H, [int]$Depth)
        $rect = Get-WindowRect $H
        $client = New-Object KaleoCi.Layers+RECT
        [void][KaleoCi.Layers]::GetClientRect($H, [ref]$client)
        $origin = New-Object KaleoCi.Layers+POINT
        [void][KaleoCi.Layers]::ClientToScreen($H, [ref]$origin)
        $name = New-Object Text.StringBuilder 128
        [void][KaleoCi.Layers]::GetClassNameW($H, $name, 128)
        $parts.Add("$('>' * $Depth)$name $($rect.Left),$($rect.Top)-$($rect.Right),$($rect.Bottom) client at $($origin.X),$($origin.Y) $($client.Right)x$($client.Bottom)")
        $child = [IntPtr]::Zero
        while ($true) {
            $child = [KaleoCi.Native]::FindWindowExW($H, $child, [NullString]::Value, [NullString]::Value)
            if ($child -eq [IntPtr]::Zero) { break }
            & $describe $child ($Depth + 1)
        }
    }
    & $describe $Hwnd 0
    return $parts -join ' | '
}

# A copy of the screen's pixels in a rectangle (physical pixels). Dispose
# of it when done.
function Get-ScreenBitmap([int]$Left, [int]$Top, [int]$Width, [int]$Height) {
    Add-Type -AssemblyName System.Drawing
    $bitmap = New-Object Drawing.Bitmap $Width, $Height
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try { $graphics.CopyFromScreen($Left, $Top, 0, 0, (New-Object Drawing.Size $Width, $Height)) } finally { $graphics.Dispose() }
    return $bitmap
}

function Format-Colour($Colour) { '#{0:X2}{1:X2}{2:X2}' -f $Colour.R, $Colour.G, $Colour.B }

function Get-ScreenPixel([int]$X, [int]$Y) {
    $bitmap = Get-ScreenBitmap $X $Y 1 1
    try { return $bitmap.GetPixel(0, 0) } finally { $bitmap.Dispose() }
}

# The largest difference in any one channel.
function Get-ColourDistance($A, $B) {
    [math]::Max([math]::Abs([int]$A.R - $B.R), [math]::Max([math]::Abs([int]$A.G - $B.G), [math]::Abs([int]$A.B - $B.B)))
}

# The screen's pixels down one column, rows $Top to $Bottom, as "#RRGGBB"
# words: where something is drawn, as opposed to where it is laid out.
function Get-ScreenColumn([int]$X, [int]$Top, [int]$Bottom) {
    $bitmap = Get-ScreenBitmap $X $Top 1 ($Bottom - $Top + 1)
    try {
        return (0..($Bottom - $Top) | ForEach-Object { Format-Colour $bitmap.GetPixel(0, $_) }) -join ' '
    } finally { $bitmap.Dispose() }
}

# The panels' names. A panel's window takes the room beside the dock and
# stays still while it is open; its card is a part of it (KD-416).
$script:panelTitles = @('Kaleo Dock Control Center', 'Kaleo Dock clock', 'Kaleo Dock hidden icons', 'Kaleo Dock search',
    'Kaleo Dock notifications', 'Kaleo Dock file shelf', 'Kaleo Dock keyboard')

# Where a window is on the screen; for an open panel, where its card is:
# the box of the rounded region it is clipped to.
function Get-WindowRect([IntPtr]$Hwnd) {
    $rect = New-Object KaleoCi.Native+RECT
    [void][KaleoCi.Native]::GetWindowRect($Hwnd, [ref]$rect)
    $box = New-Object KaleoCi.Native+RECT
    if ([KaleoCi.Native]::GetWindowRgnBox($Hwnd, [ref]$box) -ne 3) { return $rect }
    $title = New-Object Text.StringBuilder 128
    [void][KaleoCi.Native]::GetWindowTextW($Hwnd, $title, 128)
    if ($title.ToString() -notin $script:panelTitles) { return $rect }
    $card = New-Object KaleoCi.Native+RECT
    $card.Left = $rect.Left + $box.Left
    $card.Top = $rect.Top + $box.Top
    $card.Right = $rect.Left + $box.Right
    $card.Bottom = $rect.Top + $box.Bottom
    return $card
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

# The popups' shadow windows (menus, previews, tooltip: one each). True if a
# visible one holds the popup's whole rectangle, its shadow drawn round it.
function Test-GlassShadowUnder([IntPtr]$Popup) {
    $p = Get-WindowRect $Popup
    $hwnd = [IntPtr]::Zero
    while (($hwnd = [KaleoCi.Native]::FindWindowExW([IntPtr]::Zero, $hwnd, 'KaleoGlassShadow', [NullString]::Value)) -ne [IntPtr]::Zero) {
        if (-not [KaleoCi.Native]::IsWindowVisible($hwnd)) { continue }
        $s = Get-WindowRect $hwnd
        if ($s.Left -lt $p.Left -and $s.Top -lt $p.Top -and $s.Right -gt $p.Right -and $s.Bottom -gt $p.Bottom) { return $true }
    }
    return $false
}

function Test-RunOnceArmed {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce'
    $value = Get-ItemProperty -Path $key -Name 'KaleoDockTaskbarRestore' -ErrorAction SilentlyContinue
    return $null -ne $value
}

function Send-Click([int]$X, [int]$Y, [bool]$Right = $false) {
    [void][KaleoCi.Native]::SetCursorPos($X, $Y)
    Start-Sleep -Milliseconds 150
    $down, $up = if ($Right) { 0x0008, 0x0010 } else { 0x0002, 0x0004 }
    [KaleoCi.Native]::mouse_event($down, 0, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.Native]::mouse_event($up, 0, 0, 0, [UIntPtr]::Zero)
}

# Moves the pointer the way a mouse does: to a point beside the target, then
# a real relative move onto it, so the page or menu under it sees the
# pointer arrive (SetCursorPos alone sends no mouse input).
# Windows' "Animation effects" (Settings, Accessibility, Visual effects).
# GitHub's runners have them off, which the dock follows as reduced motion
# (no magnify); a real PC has them on.
function Get-AnimationEffects {
    $on = 0
    [void][KaleoCi.Native]::SpiInt(0x1042, 0, [ref]$on, 0) # SPI_GETCLIENTAREAANIMATION
    return $on -ne 0
}

function Set-AnimationEffects([bool]$On) {
    [void][KaleoCi.Native]::SpiSet(0x1043, 0, [IntPtr]([int]$On), 2) # SPIF_SENDCHANGE, not saved
}

function Move-Pointer([int]$X, [int]$Y) {
    [void][KaleoCi.Native]::SetCursorPos($X, $Y - 3)
    Start-Sleep -Milliseconds 50
    [KaleoCi.Native]::mouse_event(0x0001, 0, 3, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 50
    [KaleoCi.Native]::mouse_event(0x0001, 0, 0, 0, [UIntPtr]::Zero)
}

# Moves the pointer to an exact point with real input. Absolute moves, as a
# pen or remote desktop sends them, so pointer speed never bends the path.
function Send-PointerTo([int]$X, [int]$Y) {
    $w = [KaleoCi.Native]::GetSystemMetrics(0)
    $h = [KaleoCi.Native]::GetSystemMetrics(1)
    $nx = [uint32][math]::Round($X * 65535.0 / ($w - 1))
    $ny = [uint32][math]::Round($Y * 65535.0 / ($h - 1))
    [KaleoCi.Native]::mouse_event(0x8001, $nx, $ny, 0, [UIntPtr]::Zero) # MOVE | ABSOLUTE
}

# The menus, the previews and the tooltip share one web view window
# (src-tauri/src/popups.rs), named after what holds it: "Kaleo Dock menu",
# "Kaleo Dock previews" or "Kaleo Dock tooltip". A name finds it from when
# that popup takes it until another does. A menu's rows are menu items to
# UI Automation, named by their label. Right-clicks at a point and waits for the menu to be on
# screen and drawn (a click on its middle reaches it: while it is being
# drawn it is clipped to one pixel). Returns the rows' names;
# $script:menuRows holds them for Invoke-MenuItem.
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

function Get-MenuWindow { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock menu') }

function Test-MenuShown {
    $hwnd = Get-MenuWindow
    if ($hwnd -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($hwnd)) { return $false }
    $r = Get-WindowRect $hwnd
    return (Get-WindowAtPoint ([int](($r.Left + $r.Right) / 2)) ([int](($r.Top + $r.Bottom) / 2))) -eq $hwnd
}

function Get-MenuRows {
    $hwnd = Get-MenuWindow
    if ($hwnd -eq [IntPtr]::Zero) { return @() }
    $item = New-Object Windows.Automation.PropertyCondition(
        [Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::MenuItem)
    return @([Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, $item))
}

function Wait-Menu([long]$Since = -1) {
    try {
        Wait-Until -TimeoutMs 5000 -What 'a menu' -Condition {
            if (-not (Test-MenuShown)) { return $false }
            $script:menuRows = @(Get-MenuRows)
            $script:menuRows.Count -gt 0
        } | Out-Null
    } catch {
        # What there was instead, and the app's own words since the click,
        # so a menu that doesn't come can be read from the run.
        $hwnd = Get-MenuWindow
        $state = if ($hwnd -eq [IntPtr]::Zero) { 'no menu window' }
            elseif (-not [KaleoCi.Native]::IsWindowVisible($hwnd)) { 'the menu window is there but hidden' }
            elseif (-not (Test-MenuShown)) { 'the menu window shows, but another window is over its middle' }
            else { "the menu window shows with $(@(Get-MenuRows).Count) rows UI Automation can find" }
        Write-Host "  The menu didn't come: $state."
        if ($Since -ge 0 -and (Get-Command Read-LogSince -ErrorAction SilentlyContinue)) {
            foreach ($line in @((Read-LogSince $Since) -split "`n" | Where-Object { $_.Trim() } | Select-Object -Last 25)) {
                Write-Host "  app log: $("$line".Trim())"
            }
        }
        throw
    }
    $script:menuShown = [Diagnostics.Stopwatch]::StartNew()
    $script:menuWindow = Get-MenuWindow
    $script:menuItems = @($script:menuRows | ForEach-Object { $_.Current.Name })
    return $script:menuItems
}

function Open-ContextMenu([int]$X, [int]$Y) {
    $since = if (Get-Command Get-LogLength -ErrorAction SilentlyContinue) { Get-LogLength } else { -1 }
    Send-Click $X $Y $true
    return Wait-Menu $since
}

# What an app's menu answers for its own rows (src-tauri/src/apps.rs), and a
# widget's for the two they share (menu.rs). An app's files and tasks answer
# 100 and up.
$menuChoices = @{ 'New window' = @(1); 'Pin to dock' = @(2, 10); 'Unpin from dock' = @(3, 11); 'Close window' = @(4); 'End task' = @(8) }

function Get-MenuRow([string]$Name) { Get-MenuRows | Where-Object { $_.Current.Name -eq $Name } | Select-Object -First 1 }

# Where a row of the open menu is, once UI Automation puts it inside the
# menu window as Windows places it and at the same place in two looks. It
# can give the place in the window as it was for the menu before (KD-437).
function Wait-MenuRow([string]$Name) {
    $win = Get-WindowRect $script:menuWindow
    $before = $null
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 2000) {
        $row = Get-MenuRow $Name
        $b = if ($row) { $row.Current.BoundingRectangle }
        $inside = $null -ne $b -and -not $b.IsEmpty -and $b.Left -ge $win.Left - 1 -and $b.Right -le $win.Right + 1 -and $b.Top -ge $win.Top - 1 -and $b.Bottom -le $win.Bottom + 1
        if ($inside -and $b -eq $before) { return $b }
        if ($null -ne $before -and $b -ne $before) { Write-Host "  note: menu item '$Name' was at $before by UI Automation, $($script:menuShown.ElapsedMilliseconds) ms after the menu was there at $b (menu window $($win.Left),$($win.Top),$($win.Right),$($win.Bottom))" }
        $before = $b
        Start-Sleep -Milliseconds 100
    }
    throw "menu item '$Name' is at $before by UI Automation, not at rest inside the menu window ($($win.Left),$($win.Top),$($win.Right),$($win.Bottom))"
}

# Puts the pointer on a row of the open menu by name, where the menu shows
# it, as a hand does. The page gives the keyboard to the row the pointer is
# on, by what it has drawn and not by UI Automation's places: this waits for
# the right one to have it. Returns the point, and the row the page has
# there: $null where the menu hasn't the keyboard.
function Set-PointerOnMenuItem([string]$Name) {
    if ($script:menuItems -notcontains $Name) { throw "no menu item '$Name' (menu: $($script:menuItems -join ' | '))" }
    $left = [KaleoCi.Native]::GetSystemMetrics(76); $top = [KaleoCi.Native]::GetSystemMetrics(77)
    $on = $null
    for ($try = 1; $try -le 3; $try++) {
        $r = Wait-MenuRow $Name
        $x = [int]($r.X + $r.Width / 2)
        $y = [int]($r.Y + $r.Height / 2)
        # Off the screen, the pointer would stop at its edge and click another
        # row there, without a word (the update path's first run did).
        if ($x -lt $left -or $y -lt $top -or $x -ge $left + [KaleoCi.Native]::GetSystemMetrics(78) -or $y -ge $top + [KaleoCi.Native]::GetSystemMetrics(79)) {
            $win = Get-WindowRect $script:menuWindow
            throw "menu item '$Name' is off the screen ($x, $y): the menu is $($win.Left),$($win.Top),$($win.Right),$($win.Bottom)"
        }
        Move-Pointer $x $y
        $sw = [Diagnostics.Stopwatch]::StartNew()
        do {
            Start-Sleep -Milliseconds 100
            $on = Get-MenuRows | Where-Object { $_.Current.HasKeyboardFocus } | Select-Object -First 1 | ForEach-Object { $_.Current.Name }
        } while ($on -ne $Name -and $sw.ElapsedMilliseconds -lt 1000)
        # No row at all: the menu hasn't the keyboard, and the page can't say.
        if ($on -eq $Name -or $null -eq $on) { break }
        Write-Host "  note: UI Automation puts menu item '$Name' at $r, but the page has '$on' there, $($script:menuShown.ElapsedMilliseconds) ms after the menu was there"
    }
    if ($null -eq $on) { Write-Host "  note: no row of the menu has the keyboard with the pointer on '$Name'; clicked by UI Automation's place alone" }
    elseif ($on -ne $Name) { throw "the pointer is where UI Automation puts menu item '$Name', and the page has '$on' there" }
    return [pscustomobject]@{ X = $x; Y = $y; On = $on }
}

# Clicks a row of the open menu by name, with the mouse. Waits for the menu
# to close, and for the app to say it was that row.
function Invoke-MenuItem([string]$Name) {
    $at = Set-PointerOnMenuItem $Name
    $x = $at.X
    $y = $at.Y
    $since = if (Get-Command Get-LogLength -ErrorAction SilentlyContinue) { Get-LogLength } else { -1 }
    Send-Click $x $y
    Wait-Until -TimeoutMs 3000 -What "the menu closes after '$Name'" -Condition {
        -not [KaleoCi.Native]::IsWindowVisible($script:menuWindow)
    } | Out-Null
    if ($since -ge 0 -and $menuChoices.ContainsKey($Name)) {
        Wait-Until -TimeoutMs 2000 -What "the app's word on which row of the menu was chosen" -Condition {
            $script:menuChoice = [regex]::Match((Read-LogSince $since), 'menus: closed choice=(\d+)')
            $script:menuChoice.Success
        } | Out-Null
        $choice = [int]$script:menuChoice.Groups[1].Value
        if ($choice -notin $menuChoices[$Name]) { throw "the click on menu item '$Name' at $x, $y chose another row: $choice, not $($menuChoices[$Name] -join ' or ')" }
    }
    Move-Pointer 0 0
}

# The flyout gap (design/tokens.json dock.navWidth.flyoutGap): everything
# above the dock sits this far from the glass. In physical pixels at $Scale.
function Get-FlyoutGap([double]$Scale) { [int][math]::Round(12 * $Scale) }

# The popups' window while a panel holds it: the Control Center or the clock.
function Get-PanelHwnd {
    $h = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Control Center')
    if ($h -eq [IntPtr]::Zero) { $h = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock clock') }
    return $h
}

# The Control Center (or the panel in $Hwnd) is on screen and revealed:
# visible, clipped to its rounded card (a complex region, whose box is
# what Get-WindowRect gives for a panel), not the one clear pixel it waits behind while the page lays it
# out.
function Test-PanelShown([IntPtr]$Hwnd = (Get-PanelHwnd)) {
    if ($hwnd -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($hwnd)) { return $false }
    $p = Get-WindowRect $hwnd
    $box = New-Object KaleoCi.Native+RECT
    $kind = [KaleoCi.Native]::GetWindowRgnBox($hwnd, [ref]$box)
    return $kind -eq 3 -and ($box.Right - $box.Left) -eq ($p.Right - $p.Left) -and ($box.Bottom - $box.Top) -eq ($p.Bottom - $p.Top)
}

function Get-FlyoutHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock tooltip') }

# It is on screen and revealed, not behind the one clear pixel it waits
# behind while the UI lays it out: the tooltip clipped to its rounded shape
# (a complex region as big as the window), the dragged icon with no region
# at all (it has no blur, so its clear pixels show what is behind).
function Test-FlyoutShown {
    $hwnd = Get-FlyoutHwnd
    if ($hwnd -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($hwnd)) { return $false }
    $p = Get-WindowRect $hwnd
    $box = New-Object KaleoCi.Native+RECT
    $kind = [KaleoCi.Native]::GetWindowRgnBox($hwnd, [ref]$box)
    if ($kind -eq 0) { return $true }
    return $kind -eq 3 -and ($box.Right - $box.Left) -eq ($p.Right - $p.Left) -and ($box.Bottom - $box.Top) -eq ($p.Bottom - $p.Top)
}

# From the screen's edge to the dock's glass with "Keep windows clear of the
# dock" on (design/tokens.json), in DIP. Figma's left screen draws 16.
$script:EdgeGapDip = 8

# The dock on another edge of the screen ("Position", settings.json
# dock.edge). The running dock follows the file: it slides out, moves, and
# slides back in. Without a running dock this only writes the file, and a
# window with the dock's title is then said out loud: a quit left it.
function Set-DockEdge([ValidateSet('bottom', 'top', 'left', 'right')] [string]$Edge) {
    $file = Join-Path $script:DataDir 'settings.json'
    $settings = Get-Content $file -Raw | ConvertFrom-Json
    $settings.dock | Add-Member -NotePropertyName edge -NotePropertyValue $Edge -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
    $window = Get-DockWindowOwner
    if (-not $window) { return }
    # Whose window it is says whether a dock runs. The process list doesn't:
    # it still has a dock that ended while this script holds its handle, and
    # the window of one that just quit lasts a moment longer than it did.
    if ($window -match $script:NoOwner) {
        try { Wait-Until -TimeoutMs 3000 -What 'the ended dock''s window to go' -Condition { -not (Get-DockWindowOwner) } | Out-Null }
        catch { Write-Host "::warning::No dock runs, but its window is still there: $window" }
        return
    }
    $script:edgeRect = ''
    try {
        Wait-Until -TimeoutMs 6000 -What "the dock at rest on the $Edge edge" -Condition {
            $r = Get-DockWindowRect
            # A running dock that vanishes on its way is a finding of its own.
            if ($null -eq $r) { throw "the dock's window went while moving to the $Edge edge: $window" }
            $now = "$($r.Left),$($r.Top),$($r.Right),$($r.Bottom)"
            $still = $now -eq $script:edgeRect
            $script:edgeRect = $now
            Start-Sleep -Milliseconds 150
            $still -and (Get-DockEdge) -eq $Edge
        } | Out-Null
    } catch {
        $now = Get-DockWindowOwner
        Write-Host "  the window titled 'Kaleo Dock': $(if ($now) { "$now, at $script:edgeRect" } else { 'none' })"
        throw
    }
}

$script:NoOwner = 'no process by that id'
# Whose the window titled "Kaleo Dock" is: its class, process id and process
# name. Nothing without one.
function Get-DockWindowOwner {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $class = New-Object Text.StringBuilder 128
    [void][KaleoCi.Layers]::GetClassNameW($hwnd, $class, 128)
    [uint32]$owner = 0
    [void][KaleoCi.Layers]::GetWindowThreadProcessId($hwnd, [ref]$owner)
    # 0 is Windows' word for a window that went between the two questions. It
    # is also the id of the "Idle" process, so a dock that had just quit was
    # taken for one that runs and vanishes (KD-311).
    $process = if ($owner -ne 0) { Get-Process -Id $owner -ErrorAction SilentlyContinue }
    $name = if ($process) { $process.ProcessName } else { $script:NoOwner }
    return "class $class, process $owner ($name)"
}

# The edge the dock's glass is on: the one it lies along, and is nearest.
function Get-DockEdge {
    $r = Get-DockWindowRect
    if ($null -eq $r) { return '' }
    $screen = Get-MonitorRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock'))
    if (($r.Right - $r.Left) -ge ($r.Bottom - $r.Top)) {
        if (($r.Top - $screen.Top) -lt ($screen.Bottom - $r.Bottom)) { return 'top' }
        return 'bottom'
    }
    if (($r.Left - $screen.Left) -lt ($screen.Right - $r.Right)) { return 'left' }
    return 'right'
}

# How far $Rect is from the glass on the side the dock opens to.
function Get-GapToGlass([string]$Edge, $Glass, $Rect) {
    switch ($Edge) {
        'bottom' { return $Glass.Top - $Rect.Bottom }
        'top' { return $Rect.Top - $Glass.Bottom }
        'left' { return $Rect.Left - $Glass.Right }
        'right' { return $Glass.Left - $Rect.Right }
    }
}

# The open menu must sit fully beside the dock's glass, exactly $GapPx away
# (a pixel either way for rounding), and be the window a click on it
# reaches (above the dock, never under it). $GlassTop is the dock window's
# top while the pointer is away from it.
function Assert-MenuClearOfDock([int]$GlassTop, [int]$GapPx, [string]$What) {
    $menu = Get-WindowRect $script:menuWindow
    $dockRect = Get-DockWindowRect
    Write-Host "  $What menu: $($menu.Left),$($menu.Top)-$($menu.Right),$($menu.Bottom); glass top $GlassTop; dock window $($dockRect.Top)-$($dockRect.Bottom)"
    if ([math]::Abs($menu.Bottom - ($GlassTop - $GapPx)) -gt 1) {
        throw "the $What menu should end $GapPx px above the glass (at $($GlassTop - $GapPx)), not at $($menu.Bottom)"
    }
    $hit = Get-WindowAtPoint ([int](($menu.Left + $menu.Right) / 2)) ($menu.Bottom - 4)
    if ($hit -ne $script:menuWindow) { throw "the $What menu should be on top at its bottom edge" }
}

# Quits the dock the way a user does: right-click it, click "Quit Kaleo
# Dock" in its menu. -HoldMs leaves the menu open that long first.
# A point on the dock's glass with nothing under it, where a right-click
# opens the dock's own menu: halfway between the last app and what comes
# after it, the pinned widgets (the Widgets group, when there are any) or the
# tray tiles (the System group). A widget's tile has a menu of its own.
function Get-DockEmptyPoint {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    if ($hwnd -eq [IntPtr]::Zero) { throw 'no dock window to right-click' }
    $root = [Windows.Automation.AutomationElement]::FromHandle($hwnd)
    $named = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, 'System')
    $pinned = New-Object Windows.Automation.AndCondition(
        (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, 'Widgets')),
        (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Group)))
    $button = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    # Right after a start the window shows before its page has drawn the
    # buttons and the tray tiles, so wait for both. The tiles are looked up
    # each time: found late, they would otherwise count as apps, and the
    # point past the "last app" (the clock) would be off the glass.
    $script:dockApps = @()
    $script:dockTray = $null
    $script:dockEnd = 0 # where what comes after the apps begins
    try {
        Wait-Until -TimeoutMs 10000 -What 'app buttons and the tray tiles in the dock' -Condition {
            $script:dockTray = $root.FindFirst([Windows.Automation.TreeScope]::Descendants, $named)
            if ($null -eq $script:dockTray) { return $false }
            $script:dockEnd = $script:dockTray.Current.BoundingRectangle.Left
            $widgets = $root.FindFirst([Windows.Automation.TreeScope]::Descendants, $pinned)
            if ($null -ne $widgets) {
                # Its first tile, not the group: the glass before the tile is the group's own.
                foreach ($tile in $widgets.FindAll([Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition)) {
                    $box = $tile.Current.BoundingRectangle
                    if (-not $box.IsEmpty -and $box.Width -gt 0) { $script:dockEnd = [math]::Min($script:dockEnd, $box.Left) }
                }
            }
            $script:dockApps = @($root.FindAll([Windows.Automation.TreeScope]::Descendants, $button) |
                    ForEach-Object { $_.Current.BoundingRectangle } |
                    Where-Object { $_.Right -le $script:dockEnd })
            $script:dockApps.Count -gt 0
        } | Out-Null
    } catch { }
    $apps = $script:dockApps
    if ($null -eq $script:dockTray -or $apps.Count -eq 0) { throw "no app buttons and tray tiles in the dock to find its empty glass by ($($apps.Count) apps, tray $($null -ne $script:dockTray))" }
    $last = ($apps | Sort-Object -Property Right -Descending)[0]
    if ($script:dockEnd - $last.Right -lt 2) { throw "no empty glass in the dock to right-click: the last app ends at $($last.Right), what comes after it begins at $($script:dockEnd)" }
    $x = ($last.Right + $script:dockEnd) / 2
    return [pscustomobject]@{ X = [int]$x; Y = [int]($last.Top + $last.Height / 2) }
}

function Invoke-DockMenuQuit([int]$HoldMs = 0) {
    $at = Get-DockEmptyPoint
    [void](Open-ContextMenu $at.X $at.Y)
    if ($HoldMs -gt 0) { Start-Sleep -Milliseconds $HoldMs }
    Invoke-MenuItem 'Quit Kaleo Dock'
}

# A bright or a dark window behind the dock and its popups, in a process of
# its own (backdrop.ps1); with -SplitX, $Color left of that x and $Right
# from it on; with -ClickLog, the presses it gets go to that file; with
# -EventLog, everything the mouse does on it, in order. Returns the
# process; stop it when done.
function Start-Backdrop([string]$Color, [int]$SplitX = -1, [string]$Right = '', [string]$ClickLog = '', [string]$EventLog = '') {
    $shell = (Get-Process -Id $PID).Path
    $arguments = @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'backdrop.ps1'), '-Color', $Color)
    if ($SplitX -ge 0) { $arguments += @('-SplitX', "$SplitX", '-Right', $Right) }
    if ($ClickLog) { $arguments += @('-ClickLog', "`"$ClickLog`"") }
    if ($EventLog) { $arguments += @('-EventLog', "`"$EventLog`"") }
    $process = Start-Process -FilePath $shell -PassThru -WindowStyle Hidden -ArgumentList $arguments
    Wait-Until -TimeoutMs 15000 -What "backdrop $Color" -Condition {
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop')
        $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
    } | Out-Null
    Start-Sleep -Milliseconds 500
    return $process
}
