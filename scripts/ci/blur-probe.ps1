# Research for PR 6: on the CI runner some popups show black where Windows'
# blur behind them should be, and the rest show a flat grey whatever is
# behind them. Does a plain Win32 window with the same blur (no web view,
# nothing of the app) do the same? Over a red backdrop, a real blur shows
# red, the runner's fallback grey, the fault black.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class BlurProbe {
  public delegate IntPtr WndProc(IntPtr h, uint m, IntPtr w, IntPtr l);
  static readonly WndProc proc = Proc;
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  struct WNDCLASS { public uint style; public WndProc lpfnWndProc; public int cbClsExtra, cbWndExtra; public IntPtr hInstance, hIcon, hCursor, hbrBackground; public string lpszMenuName, lpszClassName; }
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr hwnd; public uint message; public IntPtr wParam, lParam; public uint time; public int x, y; }
  [StructLayout(LayoutKind.Sequential)] struct BLURBEHIND { public uint dwFlags; public int fEnable; public IntPtr hRgnBlur; public int fTransitionOnMaximized; }
  [StructLayout(LayoutKind.Sequential)] struct ACCENT { public int state, flags, gradient, animation; }
  [StructLayout(LayoutKind.Sequential)] struct COMPDATA { public int attribute; public IntPtr data; public IntPtr size; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WNDCLASS c);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string cls, string name, uint style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr inst, IntPtr param);
  [DllImport("user32.dll")] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern bool PeekMessageW(out MSG m, IntPtr h, uint min, uint max, uint remove);
  [DllImport("user32.dll")] static extern bool TranslateMessage(ref MSG m);
  [DllImport("user32.dll")] static extern IntPtr DispatchMessageW(ref MSG m);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint flags);
  [DllImport("user32.dll")] static extern int SetWindowRgn(IntPtr h, IntPtr rgn, bool redraw);
  [DllImport("user32.dll")] static extern int SetWindowCompositionAttribute(IntPtr h, ref COMPDATA d);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  [DllImport("gdi32.dll")] static extern IntPtr CreateRectRgn(int a, int b, int c, int d);
  [DllImport("gdi32.dll")] static extern IntPtr CreateRoundRectRgn(int a, int b, int c, int d, int e, int f);
  [DllImport("gdi32.dll")] static extern IntPtr GetStockObject(int i);
  [DllImport("dwmapi.dll")] static extern int DwmEnableBlurBehindWindow(IntPtr h, ref BLURBEHIND b);
  [DllImport("dwmapi.dll")] public static extern int DwmIsCompositionEnabled(out int on);
  [DllImport("dwmapi.dll")] public static extern int DwmFlush();
  [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int s);
  static IntPtr Proc(IntPtr h, uint m, IntPtr w, IntPtr l) { return DefWindowProcW(h, m, w, l); }
  public static IntPtr Make(int x, int y, int w, int h) {
    var c = new WNDCLASS { lpfnWndProc = proc, lpszClassName = "KaleoBlurProbe", hbrBackground = GetStockObject(4) };
    RegisterClassW(ref c);
    // WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, WS_POPUP
    var hwnd = CreateWindowExW(0x8 | 0x80 | 0x08000000, "KaleoBlurProbe", "Blur probe", 0x80000000, x, y, w, h, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
    // As tao makes a transparent window: blur behind with an empty region.
    var bb = new BLURBEHIND { dwFlags = 3, fEnable = 1, hRgnBlur = CreateRectRgn(0, 0, -1, -1) };
    DwmEnableBlurBehindWindow(hwnd, ref bb);
    return hwnd;
  }
  public static int Accent(IntPtr hwnd, int state) {
    var a = new ACCENT { state = state };
    var p = Marshal.AllocHGlobal(Marshal.SizeOf(a));
    Marshal.StructureToPtr(a, p, false);
    var d = new COMPDATA { attribute = 19, data = p, size = (IntPtr)Marshal.SizeOf(a) };
    var r = SetWindowCompositionAttribute(hwnd, ref d);
    Marshal.FreeHGlobal(p);
    return r;
  }
  public static void Round(IntPtr h, int w, int hh) { SetWindowRgn(h, CreateRoundRectRgn(0, 0, w + 1, hh + 1, 20, 20), true); }
  public static void Veil(IntPtr h) { SetWindowRgn(h, CreateRectRgn(0, 0, 1, 1), true); }
  public static void Cloak(IntPtr h, bool on) { int v = on ? 1 : 0; DwmSetWindowAttribute(h, 13, ref v, 4); }
  public static void Pump(int ms) {
    var end = Environment.TickCount + ms;
    while (Environment.TickCount < end) {
      MSG m;
      while (PeekMessageW(out m, IntPtr.Zero, 0, 0, 1)) { TranslateMessage(ref m); DispatchMessageW(ref m); }
      System.Threading.Thread.Sleep(5);
    }
  }
}
'@

function Get-Sample([int]$X, [int]$Y) {
    $b = New-Object Drawing.Bitmap 10, 10
    $g = [Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($X - 5, $Y - 5, 0, 0, $b.Size)
    $g.Dispose()
    $r = 0; $gg = 0; $bb = 0
    for ($i = 0; $i -lt 10; $i++) { for ($j = 0; $j -lt 10; $j++) { $c = $b.GetPixel($i, $j); $r += $c.R; $gg += $c.G; $bb += $c.B } }
    $b.Dispose()
    [Drawing.Color]::FromArgb([int]($r / 100), [int]($gg / 100), [int]($bb / 100))
}

function Get-Kind([Drawing.Color]$C) {
    $max = [math]::Max($C.R, [math]::Max($C.G, $C.B))
    if ($max -lt 24) { return 'black' }
    if ($C.R -gt 120 -and $C.G -lt 110) { return 'red (real blur)' }
    if ([math]::Abs($C.R - $C.G) -lt 12 -and [math]::Abs($C.G - $C.B) -lt 12) { return "grey" }
    return 'other'
}

$on = 0; [void][BlurProbe]::DwmIsCompositionEnabled([ref]$on)
$transparency = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -ErrorAction SilentlyContinue).EnableTransparency
Write-Host "composition $on; remote session $([BlurProbe]::GetSystemMetrics(0x1000)); EnableTransparency '$transparency'"
Write-Host "display adapter: $((Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name }) -join ', ')"

$backdrop = New-Object Windows.Forms.Form
$backdrop.FormBorderStyle = 'None'
$backdrop.BackColor = [Drawing.Color]::FromArgb(200, 60, 40)
$backdrop.StartPosition = 'Manual'
$backdrop.Bounds = New-Object Drawing.Rectangle 100, 100, 700, 500
$backdrop.TopMost = $true
$backdrop.Show()
[BlurProbe]::Pump(500)
Write-Host "backdrop alone: $(Get-Sample 450 350)"

$w = 240; $h = 120; $x = 330; $y = 290
$hwnd = [BlurProbe]::Make($x, $y, $w, $h)
Write-Host "accent: $([BlurProbe]::Accent($hwnd, 3))"
$cx = $x + $w / 2; $cy = $y + $h / 2

$variants = [ordered]@{
    'A: final clip while hidden, then shown (as the previews)' = {
        [BlurProbe]::Round($hwnd, $w, $h); [void][BlurProbe]::ShowWindow($hwnd, 4)
    }
    'B: shown under a 1 px clip, clip widened on screen (as menus before)' = {
        [BlurProbe]::Veil($hwnd); [void][BlurProbe]::ShowWindow($hwnd, 4); [BlurProbe]::Pump(120); [BlurProbe]::Round($hwnd, $w, $h)
    }
    'C: cloaked, clip widened, uncloaked (as menus now)' = {
        [BlurProbe]::Cloak($hwnd, $true); [BlurProbe]::Veil($hwnd); [void][BlurProbe]::ShowWindow($hwnd, 4); [BlurProbe]::Pump(120); [BlurProbe]::Round($hwnd, $w, $h); [BlurProbe]::Cloak($hwnd, $false)
    }
    'D: no clip at all' = {
        [BlurProbe]::Veil($hwnd); [void][BlurProbe]::ShowWindow($hwnd, 4); [BlurProbe]::Pump(120)
        [void][BlurProbe]::SetWindowPos($hwnd, [IntPtr]::Zero, $x, $y, $w, $h, 0x14)
        [BlurProbe]::Round($hwnd, $w, $h)
    }
}

foreach ($name in $variants.Keys) {
    $kinds = @{}
    $seen = @()
    for ($i = 0; $i -lt 20; $i++) {
        & $variants[$name]
        [BlurProbe]::Pump(300)
        [void][BlurProbe]::DwmFlush()
        $c = Get-Sample $cx $cy
        $k = Get-Kind $c
        $kinds[$k] = 1 + [int]$kinds[$k]
        $seen += "#$($c.R.ToString('X2'))$($c.G.ToString('X2'))$($c.B.ToString('X2'))"
        [void][BlurProbe]::ShowWindow($hwnd, 0)
        [BlurProbe]::Pump(150)
    }
    Write-Host "== $name"
    Write-Host "   $(($kinds.GetEnumerator() | ForEach-Object { "$($_.Key) $($_.Value)" }) -join ', ')"
    Write-Host "   $($seen -join ' ')"
}

# The same, with the blur only from DwmEnableBlurBehindWindow (no accent).
[void][BlurProbe]::Accent($hwnd, 0)
$kinds = @{}; $seen = @()
for ($i = 0; $i -lt 10; $i++) {
    [BlurProbe]::Round($hwnd, $w, $h); [void][BlurProbe]::ShowWindow($hwnd, 4); [BlurProbe]::Pump(300)
    $c = Get-Sample $cx $cy; $k = Get-Kind $c; $kinds[$k] = 1 + [int]$kinds[$k]
    $seen += "#$($c.R.ToString('X2'))$($c.G.ToString('X2'))$($c.B.ToString('X2'))"
    [void][BlurProbe]::ShowWindow($hwnd, 0); [BlurProbe]::Pump(150)
}
Write-Host "== E: no accent, empty blur region only (see-through)"
Write-Host "   $(($kinds.GetEnumerator() | ForEach-Object { "$($_.Key) $($_.Value)" }) -join ', ')"
Write-Host "   $($seen -join ' ')"
$backdrop.Close()
