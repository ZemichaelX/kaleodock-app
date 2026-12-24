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
    [DllImport("user32.dll")] static extern IntPtr CopyIcon(IntPtr icon);
    // Every picture of the test icon, copied while Explorer's call is
    // still open: afterwards its handle was no picture any more.
    public readonly List<IntPtr> Copies = new List<IntPtr>();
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
        if (mine) {
            IconOf = item.Icon;
            IntPtr copy = item.Icon != IntPtr.Zero ? CopyIcon(item.Icon) : IntPtr.Zero;
            lock (Lines) { if (copy != IntPtr.Zero) Copies.Add(copy); else Lines.Add("    (no copy of that picture could be made: error " + Marshal.GetLastWin32Error() + ")"); }
        }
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
# A third of the way through the listening the test app gives its icon a
# new tooltip, and at two thirds another picture.
if ($Log) {
    $rename = [PowerShell]::Create().AddScript({
            param($file, $ms)
            Start-Sleep -Milliseconds $ms; Set-Content "$file.rename" 'Kaleo test icon, renamed'
            Start-Sleep -Milliseconds $ms; Set-Content "$file.picture" 'another'
        }).AddArgument($Log).AddArgument([int]($ListenMs / 3))
    [void]$rename.BeginInvoke()
}
$said = $listener.Listen($ListenMs)
Write-Output "- Explorer's tray interface: $said"
$listener.Lines | ForEach-Object { Write-Output $_ }
# The pictures it handed over for the test icon, each copied during the
# call and drawn here afterwards: 1 colour would be a blank.
Add-Type -AssemblyName System.Drawing
$n = 0
foreach ($copy in $listener.Copies) {
    $n++
    try {
        $icon = [Drawing.Icon]::FromHandle($copy)
        $bitmap = $icon.ToBitmap()
        $colours = @{}
        for ($y = 0; $y -lt $bitmap.Height; $y++) { for ($x = 0; $x -lt $bitmap.Width; $x++) { $colours[$bitmap.GetPixel($x, $y).ToArgb()] = 1 } }
        $stream = New-Object IO.MemoryStream
        $bitmap.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
        Write-Output "- the test icon's picture $n, copied during the call and drawn in this process: $($bitmap.Width)x$($bitmap.Height), $($colours.Count) colour(s)"
        Write-Output "KALEO_SHOT tray-picture-$n 1/1 $([Convert]::ToBase64String($stream.ToArray()))"
        $bitmap.Dispose()
    } catch { Write-Output "- the test icon's picture $n could not be drawn here: $($_.Exception.Message)" }
}
if ($listener.Copies.Count -eq 0) { Write-Output '- no picture of the test icon was copied' }
