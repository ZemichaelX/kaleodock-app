# Which window setting lets Windows' blur fill a popup's square corners?
# A plain Win32 window, see-through the way tao makes the app's windows,
# with the popups' blur behind it and their rounded region, over a red
# window; one variant per setting the app's shared window setup
# (kaleo_core::win::frameless) uses, alone and together, and the shape the
# window library gave windows before it. This runner draws the blur black,
# so a corner pixel reads black where the region doesn't clip the blur and
# red where it does. Prints one line per variant; never fails the job.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class CornerProbe {
  public delegate IntPtr WndProc(IntPtr h, uint m, IntPtr w, IntPtr l);
  static readonly WndProc plain = Plain;
  static readonly WndProc noFrame = NoFrame;
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  struct WNDCLASS { public uint style; public WndProc lpfnWndProc; public int cbClsExtra, cbWndExtra; public IntPtr hInstance, hIcon, hCursor, hbrBackground; public string lpszMenuName, lpszClassName; }
  [StructLayout(LayoutKind.Sequential)] struct BLURBEHIND { public uint dwFlags; public int fEnable; public IntPtr hRgnBlur; public int fTransitionOnMaximized; }
  [StructLayout(LayoutKind.Sequential)] struct ACCENT { public int state, flags, gradient, animation; }
  [StructLayout(LayoutKind.Sequential)] struct COMPDATA { public int attribute; public IntPtr data; public IntPtr size; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WNDCLASS c);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string cls, string name, uint style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr inst, IntPtr param);
  [DllImport("user32.dll")] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern bool DestroyWindow(IntPtr h);
  [DllImport("user32.dll")] static extern int SetWindowCompositionAttribute(IntPtr h, ref COMPDATA d);
  [DllImport("user32.dll")] static extern int SetWindowRgn(IntPtr h, IntPtr rgn, bool redraw);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [DllImport("gdi32.dll")] static extern IntPtr CreateRectRgn(int a, int b, int c, int d);
  [DllImport("gdi32.dll")] static extern IntPtr CreateRoundRectRgn(int a, int b, int c, int d, int w, int h);
  [DllImport("gdi32.dll")] static extern IntPtr GetStockObject(int i);
  [DllImport("dwmapi.dll")] static extern int DwmEnableBlurBehindWindow(IntPtr h, ref BLURBEHIND b);
  [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, int attribute, ref int value, int size);
  [StructLayout(LayoutKind.Sequential)] struct MARGINS { public int l, r, t, b; }
  [DllImport("dwmapi.dll")] static extern int DwmExtendFrameIntoClientArea(IntPtr h, ref MARGINS m);
  [DllImport("user32.dll")] static extern bool SetLayeredWindowAttributes(IntPtr h, uint key, byte alpha, uint flags);
  static IntPtr Plain(IntPtr h, uint m, IntPtr w, IntPtr l) { return DefWindowProcW(h, m, w, l); }
  // WM_NCCALCSIZE: the whole window is client area (tao and frameless both).
  static IntPtr NoFrame(IntPtr h, uint m, IntPtr w, IntPtr l) { return m == 0x83 ? IntPtr.Zero : DefWindowProcW(h, m, w, l); }
  static bool registered;
  static void Attribute(IntPtr h, int attribute, int value) { DwmSetWindowAttribute(h, attribute, ref value, 4); }
  // flags: 1 caption styles (as tao made them) else WS_POPUP; 2 NC
  // rendering disabled; 4 NC paint off; 8 no rounding; 16 no border colour;
  // 32 transitions off; 64 region before the blur instead of after; 128
  // shown behind a one-pixel region (the app's veil), rounded later by
  // Round, on screen; 256 no blur at all (the control: corners must read
  // red); 512 layered, fully opaque; 1024 Windows' own rounding asked for;
  // 2048 the frame recalculated after the region; 4096 the glass frame
  // extended over the window instead of the empty blur region.
  public static IntPtr Make(int x, int y, int w, int h, int flags) {
    if (!registered) {
      var c = new WNDCLASS { lpfnWndProc = noFrame, lpszClassName = "KaleoCornerProbe", hbrBackground = GetStockObject(4) };
      RegisterClassW(ref c);
      registered = true;
    }
    uint style = (flags & 1) != 0 ? 0x00C00000u | 0x00080000u | 0x00020000u | 0x00010000u | 0x02000000u : 0x80000000u;
    uint ex = 0x8u | 0x80u | 0x08000000u | ((flags & 512) != 0 ? 0x80000u : 0u);
    var hwnd = CreateWindowExW(ex, "KaleoCornerProbe", "Kaleo CI corner probe", style, x, y, w, h, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
    SetWindowPos(hwnd, IntPtr.Zero, 0, 0, 0, 0, 0x0020 | 0x0002 | 0x0001 | 0x0004 | 0x0010);
    if ((flags & 512) != 0) SetLayeredWindowAttributes(hwnd, 0, 255, 2);
    if ((flags & 4096) != 0) {
      var m = new MARGINS { l = -1, r = -1, t = -1, b = -1 };
      DwmExtendFrameIntoClientArea(hwnd, ref m);
    } else {
      var bb = new BLURBEHIND { dwFlags = 3, fEnable = 1, hRgnBlur = CreateRectRgn(0, 0, -1, -1) };
      DwmEnableBlurBehindWindow(hwnd, ref bb);
    }
    if ((flags & 2) != 0) Attribute(hwnd, 2, 1);
    if ((flags & 4) != 0) Attribute(hwnd, 4, 0);
    if ((flags & 32) != 0) Attribute(hwnd, 3, 1);
    if ((flags & 8) != 0) Attribute(hwnd, 33, 1);
    if ((flags & 1024) != 0) Attribute(hwnd, 33, 2);
    if ((flags & 16) != 0) Attribute(hwnd, 34, unchecked((int)0xFFFFFFFE));
    if ((flags & 64) != 0) SetWindowRgn(hwnd, CreateRoundRectRgn(0, 0, w + 1, h + 1, 40, 40), true);
    if ((flags & 256) == 0) Accent(hwnd, 3);
    if ((flags & 128) != 0) SetWindowRgn(hwnd, CreateRectRgn(0, 0, 1, 1), true);
    else if ((flags & 64) == 0) SetWindowRgn(hwnd, CreateRoundRectRgn(0, 0, w + 1, h + 1, 40, 40), true);
    if ((flags & 2048) != 0) SetWindowPos(hwnd, IntPtr.Zero, 0, 0, 0, 0, 0x0020 | 0x0002 | 0x0001 | 0x0004 | 0x0010);
    return hwnd;
  }
  static void Accent(IntPtr hwnd, int state) {
    var a = new ACCENT { state = state };
    var p = Marshal.AllocHGlobal(Marshal.SizeOf(a));
    Marshal.StructureToPtr(a, p, false);
    var d = new COMPDATA { attribute = 19, data = p, size = (IntPtr)Marshal.SizeOf(a) };
    SetWindowCompositionAttribute(hwnd, ref d);
    Marshal.FreeHGlobal(p);
  }
  // The veiled window, on screen, takes its rounded region; then, by
  // `after`: 0 nothing, 1 the blur set again, 2 the blur off and on again,
  // 3 hidden and shown again.
  public static void Round(IntPtr hwnd, int w, int h, int after) {
    SetWindowRgn(hwnd, CreateRoundRectRgn(0, 0, w + 1, h + 1, 40, 40), true);
    if (after == 1) Accent(hwnd, 3);
    if (after == 2) { Accent(hwnd, 0); Accent(hwnd, 3); }
    if (after == 3) { ShowWindow(hwnd, 0); ShowWindow(hwnd, 4); }
  }
}
'@

function Wait-Pumped([int]$Ms) {
    $until = [DateTime]::UtcNow.AddMilliseconds($Ms)
    while ([DateTime]::UtcNow -lt $until) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 }
}
function Read-Pixel([int]$X, [int]$Y) {
    $bitmap = New-Object Drawing.Bitmap 1, 1
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($X, $Y, 0, 0, $bitmap.Size)
    $graphics.Dispose()
    $c = $bitmap.GetPixel(0, 0)
    $bitmap.Dispose()
    return "#$($c.R.ToString('X2'))$($c.G.ToString('X2'))$($c.B.ToString('X2'))"
}

$red = New-Object Windows.Forms.Form
$red.FormBorderStyle = 'None'
$red.BackColor = [Drawing.Color]::FromArgb(200, 60, 40)
$red.StartPosition = 'Manual'
$red.Bounds = New-Object Drawing.Rectangle 100, 100, 400, 300
$red.TopMost = $true
$red.ShowInTaskbar = $false
$red.Show()
Wait-Pumped 300

$all = 2 + 4 + 8 + 16 + 32
$variants = [ordered]@{
    'control: no blur, rounded' = @(256, -1)
    'control: no blur, frameless, rounded' = @(($all + 256), -1)
    'before (caption styles, no attributes)' = @(1, -1)
    'frameless (popup style, every attribute)' = @($all, -1)
    'popup style, no attributes' = @(0, -1)
    'popup style, NC rendering disabled only' = @(2, -1)
    'popup style, no rounding only' = @(8, -1)
    'frameless, region before the blur' = @(($all + 64), -1)
    'frameless, rounded on screen after the veil' = @(($all + 128), 0)
    'frameless, rounded on screen, blur set again' = @(($all + 128), 1)
    'frameless, rounded on screen, blur off and on' = @(($all + 128), 2)
    'before, rounded on screen after the veil' = @((1 + 128), 0)
    'popup style, rounded on screen after the veil' = @(128, 0)
    'frameless, rounded on screen, hidden and shown' = @(($all + 128), 3)
    'frameless, layered' = @(($all + 512), -1)
    'popup style, layered' = @(512, -1)
    'popup style, Windows rounding asked for' = @(1024, -1)
    'frameless, frame recalculated' = @(($all + 2048), -1)
    'popup style, glass frame over the window' = @(4096, -1)
    'frameless, glass frame over the window' = @(($all + 4096), -1)
}
$lines = @()
foreach ($variant in $variants.GetEnumerator()) {
    $flags, $after = $variant.Value
    $hwnd = [CornerProbe]::Make(200, 175, 200, 150, $flags)
    [void][CornerProbe]::ShowWindow($hwnd, 4)
    Wait-Pumped 400
    if ($after -ge 0) {
        [CornerProbe]::Round($hwnd, 200, 150, $after)
    }
    Wait-Pumped 700
    $corner = Read-Pixel 201 176
    $other = Read-Pixel 398 323
    $centre = Read-Pixel 300 250
    $outside = Read-Pixel 150 150
    [void][CornerProbe]::DestroyWindow($hwnd)
    Wait-Pumped 200
    $clipped = $corner -eq '#C83C28' -and $other -eq '#C83C28'
    $line = "corner-probe | $($variant.Key) | corners $corner $other | centre $centre | red form $outside | $(if ($clipped) { 'clipped' } else { 'NOT CLIPPED' })"
    Write-Host $line
    $lines += $line
}
$red.Close()
"## Corner probe`n`n$($lines -join "`n")`n" | Out-File -Append -FilePath $env:GITHUB_STEP_SUMMARY
