// A program of its own that says whether the Windows taskbar is on screen,
// without asking Kaleo Dock (not its --status, not its journal): it asks
// Windows which window is on top at three points of the primary screen's
// bottom row, a quarter, half and three quarters across. The taskbar is
// seen when all three belong to it (Shell_TrayWnd). An auto-hidden taskbar
// keeps a thin edge on screen there, so the same points find it.
// Exit code 0 when seen, 1 when not; one line says what was at each point.
using System;
using System.Runtime.InteropServices;
using System.Text;

static class TaskbarSeen {
    [StructLayout(LayoutKind.Sequential)] struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] struct MONITORINFO { public int Size; public RECT Monitor, Work; public uint Flags; }
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(POINT point, uint flags);
    [DllImport("user32.dll")] static extern bool GetMonitorInfoW(IntPtr monitor, ref MONITORINFO info);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT point);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flags);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);

    static int Main() {
        SetProcessDPIAware();
        var info = new MONITORINFO { Size = Marshal.SizeOf(typeof(MONITORINFO)) };
        GetMonitorInfoW(MonitorFromPoint(new POINT(), 1 /* MONITOR_DEFAULTTOPRIMARY */), ref info);
        var m = info.Monitor;
        var found = new string[3];
        var seen = true;
        for (var i = 0; i < 3; i++) {
            var point = new POINT { X = m.Left + (m.Right - m.Left) * (i + 1) / 4, Y = m.Bottom - 1 };
            var root = GetAncestor(WindowFromPoint(point), 2 /* GA_ROOT */);
            var name = new StringBuilder(128);
            if (root != IntPtr.Zero) GetClassNameW(root, name, name.Capacity);
            found[i] = point.X + "," + point.Y + "=" + (name.Length > 0 ? name.ToString() : "nothing");
            if (name.ToString() != "Shell_TrayWnd") seen = false;
        }
        Console.WriteLine((seen ? "seen " : "not seen ") + string.Join(" ", found));
        return seen ? 0 : 1;
    }
}
