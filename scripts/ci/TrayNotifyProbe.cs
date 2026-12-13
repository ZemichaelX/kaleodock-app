// Reads the shell's own notification-area data, as Windows' "Other system
// tray icons" settings do: ITrayNotify (CLSID_TrayNotify, served by
// Explorer) calls back with every icon it holds and every change to one.
// Undocumented; the interface layout is the one tray tools have used
// since Windows 8. Logs each callback to notify.log and saves the probe
// app's icons as PNGs, so CI shows whether a changed icon arrives.
// Quits when notify-quit appears in the work folder.
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;

[ComImport, Guid("D782CCBA-AFB0-43F1-94DB-FDA3779EACCB"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface INotificationCB
{
    void Notify(uint nEvent, IntPtr item);
}

// Windows 8 and later.
[ComImport, Guid("D133CE13-3537-48BA-93A7-AFCD5D2053B4"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface ITrayNotify
{
    [PreserveSig] int RegisterCallback(INotificationCB callback, out uint handle);
    [PreserveSig] int UnregisterCallback(uint handle);
}

// Windows 7.
[ComImport, Guid("FB852B2C-6BAD-4605-9551-F15F87830935"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface ITrayNotifyWin7
{
    [PreserveSig] int RegisterCallback(INotificationCB callback);
}

[ComVisible(true), ClassInterface(ClassInterfaceType.None)]
class Callback : INotificationCB
{
    public void Notify(uint nEvent, IntPtr item)
    {
        try { Program.Seen(nEvent, item); }
        catch (Exception e) { Program.Log("notify threw " + e.GetType().Name + ": " + e.Message); }
    }
}

static class Program
{
    static string work;
    static string shots;
    static int saved;
    static readonly object gate = new object();

    public static void Log(string line)
    {
        lock (gate)
        {
            File.AppendAllText(Path.Combine(work, "notify.log"), DateTime.Now.ToString("HH:mm:ss.fff") + " " + line + Environment.NewLine);
        }
    }

    // NOTIFYITEM: exe name, tip, icon, window, preference, id, guid.
    public static void Seen(uint nEvent, IntPtr p)
    {
        int ptr = IntPtr.Size;
        string exe = Marshal.PtrToStringUni(Marshal.ReadIntPtr(p, 0)) ?? "";
        string tip = Marshal.PtrToStringUni(Marshal.ReadIntPtr(p, ptr)) ?? "";
        IntPtr icon = Marshal.ReadIntPtr(p, 2 * ptr);
        IntPtr hwnd = Marshal.ReadIntPtr(p, 3 * ptr);
        int preference = Marshal.ReadInt32(p, 4 * ptr);
        int id = Marshal.ReadInt32(p, 4 * ptr + 4);
        byte[] g = new byte[16];
        Marshal.Copy(new IntPtr(p.ToInt64() + 4 * ptr + 8), g, 0, 16);
        string line = string.Format("notify event={0} exe={1} id={2} hwnd={3} preference={4} icon={5} guid={6} tip='{7}'",
            nEvent, Path.GetFileName(exe), id, hwnd, preference, icon == IntPtr.Zero ? "none" : "yes", new Guid(g),
            tip.Replace("\r", " ").Replace("\n", " "));
        if (icon != IntPtr.Zero && exe.IndexOf("KaleoTrayProbe", StringComparison.OrdinalIgnoreCase) >= 0)
        {
            try
            {
                using (Icon i = Icon.FromHandle(icon))
                using (Bitmap b = i.ToBitmap())
                {
                    Color c = b.GetPixel(b.Width / 2, b.Height / 2);
                    int n = Interlocked.Increment(ref saved);
                    string name = string.Format("n-{0:00}-id{1}", n, id);
                    b.Save(Path.Combine(shots, name + ".png"), ImageFormat.Png);
                    line += string.Format(" {0}x{1} centre=#{2:X2}{3:X2}{4:X2} saved {5}", b.Width, b.Height, c.R, c.G, c.B, name);
                }
            }
            catch (Exception e) { line += " icon unreadable: " + e.Message; }
        }
        Log(line);
    }

    [MTAThread]
    static int Main(string[] args)
    {
        work = args[0];
        shots = args[1];
        object tray;
        try
        {
            tray = Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("25DEAD04-1EAC-4911-9E3A-AD0A4AB560FD")));
        }
        catch (Exception e)
        {
            Log("create threw 0x" + Marshal.GetHRForException(e).ToString("X8") + " " + e.Message);
            return 1;
        }
        Callback callback = new Callback();
        uint handle = 0;
        ITrayNotify modern = tray as ITrayNotify;
        if (modern != null)
        {
            Log("ITrayNotify (Windows 8+) found");
            int hr = modern.RegisterCallback(callback, out handle);
            Log("RegisterCallback hr=0x" + hr.ToString("X8") + " handle=" + handle);
        }
        else
        {
            ITrayNotifyWin7 old = tray as ITrayNotifyWin7;
            if (old == null) { Log("neither ITrayNotify interface"); return 2; }
            Log("only ITrayNotify (Windows 7) found");
            Log("RegisterCallback hr=0x" + old.RegisterCallback(callback).ToString("X8"));
        }
        string quit = Path.Combine(work, "notify-quit");
        while (!File.Exists(quit)) Thread.Sleep(100);
        if (modern != null)
        {
            try { Log("UnregisterCallback hr=0x" + modern.UnregisterCallback(handle).ToString("X8")); }
            catch (Exception e) { Log("UnregisterCallback threw " + e.Message); }
        }
        return 0;
    }
}
