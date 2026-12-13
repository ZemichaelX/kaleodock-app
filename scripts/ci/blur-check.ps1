# Can this machine draw the blur the popups use? Shows a red window, then a
# plain Win32 window over it with the same blur behind it (accent
# ACCENT_ENABLE_BLURBEHIND), and prints what shows through: "blur" (red),
# or "black". GitHub's runners (Hyper-V video, no GPU) draw it black every
# time, nothing of the app involved; research run on PR 6. Used by
# design.ps1 to know whether a black popup card means anything.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class BlurCheck {
  public delegate IntPtr WndProc(IntPtr h, uint m, IntPtr w, IntPtr l);
  static readonly WndProc proc = Proc;
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  struct WNDCLASS { public uint style; public WndProc lpfnWndProc; public int cbClsExtra, cbWndExtra; public IntPtr hInstance, hIcon, hCursor, hbrBackground; public string lpszMenuName, lpszClassName; }
  [StructLayout(LayoutKind.Sequential)] struct BLURBEHIND { public uint dwFlags; public int fEnable; public IntPtr hRgnBlur; public int fTransitionOnMaximized; }
  [StructLayout(LayoutKind.Sequential)] struct ACCENT { public int state, flags, gradient, animation; }
  [StructLayout(LayoutKind.Sequential)] struct COMPDATA { public int attribute; public IntPtr data; public IntPtr size; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WNDCLASS c);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string cls, string name, uint style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr inst, IntPtr param);
  [DllImport("user32.dll")] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] static extern int SetWindowCompositionAttribute(IntPtr h, ref COMPDATA d);
  [DllImport("gdi32.dll")] static extern IntPtr CreateRectRgn(int a, int b, int c, int d);
  [DllImport("gdi32.dll")] static extern IntPtr GetStockObject(int i);
  [DllImport("dwmapi.dll")] static extern int DwmEnableBlurBehindWindow(IntPtr h, ref BLURBEHIND b);
  static IntPtr Proc(IntPtr h, uint m, IntPtr w, IntPtr l) { return DefWindowProcW(h, m, w, l); }
  // A borderless, topmost tool window, see-through the way tao makes the
  // app's windows (blur behind with an empty region), then given the
  // popups' blur. Painted black, which the blur treats as clear.
  public static IntPtr Make(int x, int y, int w, int h) {
    var c = new WNDCLASS { lpfnWndProc = proc, lpszClassName = "KaleoBlurCheck", hbrBackground = GetStockObject(4) };
    RegisterClassW(ref c);
    var hwnd = CreateWindowExW(0x8 | 0x80 | 0x08000000, "KaleoBlurCheck", "Kaleo CI blur check", 0x80000000, x, y, w, h, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
    var bb = new BLURBEHIND { dwFlags = 3, fEnable = 1, hRgnBlur = CreateRectRgn(0, 0, -1, -1) };
    DwmEnableBlurBehindWindow(hwnd, ref bb);
    var a = new ACCENT { state = 3 };
    var p = Marshal.AllocHGlobal(Marshal.SizeOf(a));
    Marshal.StructureToPtr(a, p, false);
    var d = new COMPDATA { attribute = 19, data = p, size = (IntPtr)Marshal.SizeOf(a) };
    SetWindowCompositionAttribute(hwnd, ref d);
    Marshal.FreeHGlobal(p);
    return hwnd;
  }
}
'@

function Wait-Pumped([int]$Ms) {
    $until = [DateTime]::UtcNow.AddMilliseconds($Ms)
    while ([DateTime]::UtcNow -lt $until) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 }
}

$red = New-Object Windows.Forms.Form
$red.FormBorderStyle = 'None'
$red.BackColor = [Drawing.Color]::FromArgb(200, 60, 40)
$red.StartPosition = 'Manual'
$red.Bounds = New-Object Drawing.Rectangle 100, 100, 400, 300
$red.TopMost = $true
$red.ShowInTaskbar = $false
$red.Show()
$hwnd = [BlurCheck]::Make(200, 175, 200, 150)
[void][BlurCheck]::ShowWindow($hwnd, 4)
Wait-Pumped 600
$bitmap = New-Object Drawing.Bitmap 10, 10
$graphics = [Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen(295, 245, 0, 0, $bitmap.Size)
$graphics.Dispose()
$c = $bitmap.GetPixel(5, 5)
$bitmap.Dispose()
[void][BlurCheck]::ShowWindow($hwnd, 0)
$red.Close()
$seen = "#$($c.R.ToString('X2'))$($c.G.ToString('X2'))$($c.B.ToString('X2'))"
if ([math]::Max($c.R, [math]::Max($c.G, $c.B)) -lt 24) { "black $seen" } else { "blur $seen" }
