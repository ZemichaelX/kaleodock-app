# A window in real exclusive full screen (Direct3D 9, not a borderless
# window), for full-screen.ps1: what a game does when it takes the whole
# screen for itself. It writes "ready" to -Said once the device is made
# and then draws a plain colour until it is stopped. Where this PC can't
# make such a device (a runner with no display adapter that offers it), it
# writes "cannot" with Direct3D's code and ends with 3: the caller then
# says so and judges nothing.
param(
    [Parameter(Mandatory)] [string]$Said,
    [string]$Title = 'Kaleo CI exclusive'
)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
namespace KaleoCi {
public static class Exclusive {
    [DllImport("d3d9.dll")] static extern IntPtr Direct3DCreate9(uint sdk);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateWindowExW(uint ex, string cls, string title, uint style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr instance, IntPtr param);
    [DllImport("user32.dll")] static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll")] static extern bool PeekMessageW(out MSG msg, IntPtr hwnd, uint min, uint max, uint remove);
    [DllImport("user32.dll")] static extern bool TranslateMessage(ref MSG msg);
    [DllImport("user32.dll")] static extern IntPtr DispatchMessageW(ref MSG msg);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr hwnd);
    [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr hwnd; public uint message; public IntPtr wParam, lParam; public uint time; public int x, y; }
    [StructLayout(LayoutKind.Sequential)] struct DISPLAYMODE { public uint Width, Height, RefreshRate, Format; }
    [StructLayout(LayoutKind.Sequential)] struct PRESENT {
        public uint BackBufferWidth, BackBufferHeight, BackBufferFormat, BackBufferCount, MultiSampleType, MultiSampleQuality, SwapEffect;
        public IntPtr hDeviceWindow;
        public int Windowed, EnableAutoDepthStencil;
        public uint AutoDepthStencilFormat, Flags, FullScreen_RefreshRateInHz, PresentationInterval;
    }
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate int GetAdapterDisplayModeFn(IntPtr self, uint adapter, out DISPLAYMODE mode);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate int CreateDeviceFn(IntPtr self, uint adapter, uint type, IntPtr focus, uint flags, ref PRESENT present, out IntPtr device);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate int ClearFn(IntPtr self, uint count, IntPtr rects, uint flags, uint colour, float z, uint stencil);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate int PresentFn(IntPtr self, IntPtr source, IntPtr dest, IntPtr window, IntPtr dirty);
    // A method of a COM object, by its place in the object's table.
    static T Slot<T>(IntPtr obj, int index) {
        IntPtr table = Marshal.ReadIntPtr(obj);
        return Marshal.GetDelegateForFunctionPointer<T>(Marshal.ReadIntPtr(table, index * IntPtr.Size));
    }
    // Draws until the process is stopped. Returns Direct3D's code if the
    // device can't be made (after writing "cannot" to `said`).
    public static int Run(string title, string said) {
        int w = GetSystemMetrics(0), h = GetSystemMetrics(1); // SM_CXSCREEN, SM_CYSCREEN
        // WS_POPUP | WS_VISIBLE, on the ready-made "STATIC" class: no class to register.
        IntPtr hwnd = CreateWindowExW(0, "STATIC", title, 0x90000000, 0, 0, w, h, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
        if (hwnd == IntPtr.Zero) { File.WriteAllText(said, "cannot: no window, error " + Marshal.GetLastWin32Error()); return 1; }
        SetForegroundWindow(hwnd);
        IntPtr d3d = Direct3DCreate9(32); // D3D_SDK_VERSION
        if (d3d == IntPtr.Zero) { File.WriteAllText(said, "cannot: no Direct3D 9 here"); return 1; }
        DISPLAYMODE mode;
        int hr = Slot<GetAdapterDisplayModeFn>(d3d, 8)(d3d, 0, out mode);
        if (hr < 0) { File.WriteAllText(said, "cannot: no display mode, 0x" + hr.ToString("X8")); return hr; }
        var present = new PRESENT {
            BackBufferWidth = mode.Width, BackBufferHeight = mode.Height, BackBufferFormat = mode.Format, BackBufferCount = 1,
            SwapEffect = 1, // D3DSWAPEFFECT_DISCARD
            hDeviceWindow = hwnd, Windowed = 0, FullScreen_RefreshRateInHz = mode.RefreshRate,
        };
        IntPtr device;
        // The adapter's own device (D3DDEVTYPE_HAL), software vertex processing.
        hr = Slot<CreateDeviceFn>(d3d, 16)(d3d, 0, 1, hwnd, 0x20, ref present, out device);
        if (hr < 0 || device == IntPtr.Zero) { File.WriteAllText(said, "cannot: no exclusive device, 0x" + hr.ToString("X8")); return hr < 0 ? hr : 1; }
        var clear = Slot<ClearFn>(device, 43);
        var show = Slot<PresentFn>(device, 17);
        File.WriteAllText(said, "ready " + mode.Width + "x" + mode.Height);
        MSG msg;
        while (true) {
            while (PeekMessageW(out msg, IntPtr.Zero, 0, 0, 1)) { TranslateMessage(ref msg); DispatchMessageW(ref msg); }
            clear(device, 0, IntPtr.Zero, 1, 0xFF203040, 1f, 0); // D3DCLEAR_TARGET
            show(device, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
            Thread.Sleep(30);
        }
    }
}
}
'@
$code = [KaleoCi.Exclusive]::Run($Title, $Said)
exit $(if ($code -eq 0) { 0 } else { 3 })
