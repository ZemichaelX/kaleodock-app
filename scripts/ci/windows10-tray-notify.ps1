# Explorer's own interface for the tray (ITrayNotify): it calls back once
# for every icon it has, with the icon's picture, tooltip, program and
# window, and again when one comes, changes or goes. Not documented, but
# long in use (Windows' old Notification Area Icons page, and Chrome to
# show its own icon). For windows10-facts.ps1: does it answer another
# process on this Windows, what does it say about a test icon, does it
# tell of a new tooltip, and what of an icon whose app has ended?
# Run with Windows PowerShell. It reads only.
param(
    [Parameter(Mandatory)] [string]$Tip,
    # The test app's log; "$Log.rename" holding a tooltip renames its icon.
    [string]$Log = '',
    [int]$ListenMs = 5000
)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Threading;
namespace KaleoCi {
// The two texts stay pointers: they are Explorer's (or the proxy's) to
// free. Taken as strings by reference, .NET frees them a second time on
// the way back, and the process dies without a word (run 51523714079).
[StructLayout(LayoutKind.Sequential)]
public struct NOTIFYITEM {
    public IntPtr Exe;
    public IntPtr Tip;
    public IntPtr Icon;
    public IntPtr Window;
    public uint Preference;
    public uint Id;
    public Guid Item;
}
[ComImport, Guid("D782CCBA-AFB0-43F1-94DB-FDA3779EACCB"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface INotificationCB {
    [PreserveSig] int Notify(uint what, IntPtr item);
}
// As Windows 8 and later have it.
[ComImport, Guid("D133CE13-3537-48BA-93A7-AFCD5D2053B4"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface ITrayNotify {
    [PreserveSig] int RegisterCallback([MarshalAs(UnmanagedType.Interface)] INotificationCB callback, out uint handle);
    [PreserveSig] int UnregisterCallback(ref uint handle);
    [PreserveSig] int SetPreference(IntPtr item);
    [PreserveSig] int EnableAutoTray(int enabled);
    [PreserveSig] int DoAction(int enabled);
}
public class TrayListener : INotificationCB {
    [DllImport("user32.dll")] static extern bool IsWindow(IntPtr hwnd);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    public readonly List<string> Lines = new List<string>();
    public IntPtr IconOf = IntPtr.Zero;
    readonly string tip;
    public TrayListener(string tip) { this.tip = tip; }
    public int Notify(uint what, IntPtr given) {
        if (given == IntPtr.Zero) { lock (Lines) Lines.Add("    event " + what + ": no icon given"); return 0; }
        var item = (NOTIFYITEM)Marshal.PtrToStructure(given, typeof(NOTIFYITEM));
        string tip = item.Tip != IntPtr.Zero ? Marshal.PtrToStringUni(item.Tip) : "";
        string exe = item.Exe != IntPtr.Zero ? Marshal.PtrToStringUni(item.Exe) : "";
        uint pid = 0;
        if (item.Window != IntPtr.Zero) GetWindowThreadProcessId(item.Window, out pid);
        bool mine = tip.StartsWith("Kaleo test", StringComparison.Ordinal);
        if (mine) IconOf = item.Icon;
        lock (Lines) Lines.Add((mine ? "  * " : "    ") + "event " + what + ": '" + tip.Replace("\n", " / ") + "' program '" + exe + "' picture "
            + (item.Icon != IntPtr.Zero ? "yes" : "no") + ", window " + (item.Window != IntPtr.Zero ? (IsWindow(item.Window) ? "alive, process " + pid : "gone") : "none")
            + ", preference " + item.Preference + ", id " + item.Id + ", item " + item.Item);
        return 0;
    }
    // Registers, listens for `ms`, unregisters. On a thread of its own, in
    // the multithreaded apartment, so the calls back need no message loop.
    public string Listen(int ms) {
        string said = null;
        var thread = new Thread(() => {
            try {
                Type type = Type.GetTypeFromCLSID(new Guid("25DEAD04-1EAC-4911-9E3A-AD0A4AB560FD"));
                var tray = (ITrayNotify)Activator.CreateInstance(type);
                uint handle;
                int hr = tray.RegisterCallback(this, out handle);
                if (hr < 0) { said = "RegisterCallback said 0x" + hr.ToString("X8"); return; }
                int listed;
                lock (Lines) listed = Lines.Count;
                Thread.Sleep(ms);
                tray.UnregisterCallback(ref handle);
                int after;
                lock (Lines) after = Lines.Count;
                said = "registered; " + listed + " call(s) back at once, " + (after - listed) + " more while listening";
            } catch (Exception e) { said = "failed: " + e.GetType().Name + ": " + e.Message; }
        });
        thread.SetApartmentState(ApartmentState.MTA);
        thread.Start();
        thread.Join(ms + 20000);
        return said ?? "no answer in time";
    }
}
}
'@
$listener = New-Object KaleoCi.TrayListener $Tip
# Half way through the listening, the test app gives its icon a new tooltip.
if ($Log) {
    $rename = [PowerShell]::Create().AddScript({ param($file, $ms) Start-Sleep -Milliseconds $ms; Set-Content "$file.rename" 'Kaleo test icon, renamed' }).AddArgument($Log).AddArgument([int]($ListenMs / 2))
    [void]$rename.BeginInvoke()
}
$said = $listener.Listen($ListenMs)
Write-Output "- Explorer's tray interface: $said"
$listener.Lines | ForEach-Object { Write-Output $_ }
if ($listener.IconOf -ne [IntPtr]::Zero) {
    # The picture it handed over, drawn here: 1 colour would be a blank.
    try {
        Add-Type -AssemblyName System.Drawing
        $icon = [Drawing.Icon]::FromHandle($listener.IconOf)
        $bitmap = $icon.ToBitmap()
        $colours = @{}
        for ($y = 0; $y -lt $bitmap.Height; $y++) { for ($x = 0; $x -lt $bitmap.Width; $x++) { $colours[$bitmap.GetPixel($x, $y).ToArgb()] = 1 } }
        Write-Output "- the test icon's picture, drawn in this process: $($bitmap.Width)x$($bitmap.Height), $($colours.Count) colour(s)"
        $bitmap.Dispose()
    } catch { Write-Output "- the test icon's picture could not be drawn here: $($_.Exception.Message)" }
}
