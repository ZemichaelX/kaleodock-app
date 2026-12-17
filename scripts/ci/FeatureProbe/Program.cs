// Research probe for docs/research-system-features.md: Do Not Disturb,
// night light and package identity, tried from a plain user-level process.
// Each command prints "key: value" lines. Undocumented routes are labelled
// as such. features-probe.ps1 runs every command in its own process, so a
// wrong guess at an undocumented interface ends only that process.
using System;
using System.Runtime.InteropServices;
using System.IO;
using System.Text;
using System.Threading;
using Microsoft.Win32;

internal static class Program
{
    private static int Main(string[] args)
    {
        // Started by AUMID with no arguments (explorer shell:AppsFolder):
        // write the identity report next to the probe's output folder.
        if (args.Length == 0)
        {
            string file = System.IO.Path.GetFullPath(System.IO.Path.Combine(AppContext.BaseDirectory, @"..\..\out\identity-noargs.txt"));
            return Identity.ToFile(file);
        }
        // "tofile <path> <command...>": for runs started by AUMID, where
        // nothing reads the console.
        if (args[0] == "tofile" && args.Length > 2)
        {
            var w = new StreamWriter(args[1]) { AutoFlush = true };
            Console.SetOut(w);
            args = args[2..];
        }
        string cmd = args[0];
        try
        {
            switch (cmd)
            {
                case "state": State(); return 0;
                case "dnd-set": return QuietHours.Set(args[1]);
                case "focus-start": return Focus.Start();
                case "focus-stop": return Focus.Stop();
                case "night-read": Night.Read(); return 0;
                case "mag-hold": return Mag.Hold(int.Parse(args[1]));
                case "mag-get": return Mag.Get();
                case "gamma": return Gamma.Try();
                case "identity": Identity.Report(); return 0;
                case "token": Token.Report(); return 0;
                case "listen": return Listen.Run(int.Parse(args[1]));
                case "identity-file": return Identity.ToFile(args[1]);
                case "medium": return Medium.Run(string.Join(" ", args, 1, args.Length - 1));
                case "activate": return Activation.Start(args[1], args.Length > 2 ? string.Join(" ", args, 2, args.Length - 2) : "");
                default:
                    Console.WriteLine("usage: state | dnd-set <profile> | focus-start | focus-stop | night-read | mag-hold <s> | mag-get | gamma | identity | identity-file <path> | activate <aumid> [args]");
                    return 2;
            }
        }
        catch (Exception e)
        {
            Console.WriteLine($"error: {e.GetType().Name} 0x{e.HResult:X8} {e.Message}");
            return 1;
        }
    }

    // Everything we can read about Do Not Disturb, in one place, so before
    // and after a switch can be compared line by line.
    private static void State()
    {
        Shell.QueryNotificationState();
        Wnf.QuietHoursProfile();
        QuietHours.Get();
        Focus.Read();
        Registry2.DumpValues(@"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings", "notif-settings");
        Registry2.DumpCloudStore("quiet|focus|dnd|notification");
    }
}

// Documented: SHQueryUserNotificationState (shellapi.h).
internal static class Shell
{
    [DllImport("shell32.dll")]
    private static extern int SHQueryUserNotificationState(out int state);

    public static void QueryNotificationState()
    {
        int hr = SHQueryUserNotificationState(out int s);
        string name = s switch
        {
            1 => "QUNS_NOT_PRESENT",
            2 => "QUNS_BUSY",
            3 => "QUNS_RUNNING_D3D_FULL_SCREEN",
            4 => "QUNS_PRESENTATION_MODE",
            5 => "QUNS_ACCEPTS_NOTIFICATIONS",
            6 => "QUNS_QUIET_TIME",
            7 => "QUNS_APP",
            _ => "unknown",
        };
        Console.WriteLine($"shqueryusernotificationstate: hr=0x{hr:X8} state={s} {name}");
    }
}

// Undocumented: the shell's quiet-hours profile, published through WNF.
internal static class Wnf
{
    // WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED, as listed by public WNF
    // name tables. Undocumented; the probe reports whether it answers.
    private const ulong QuietHoursActiveProfileChanged = 0x0D83063EA3BF1C75;

    [DllImport("ntdll.dll")]
    private static extern int NtQueryWnfStateData(ref ulong stateName, IntPtr typeId, IntPtr explicitScope, out uint changeStamp, byte[] buffer, ref uint bufferSize);

    public static void QuietHoursProfile()
    {
        ulong name = QuietHoursActiveProfileChanged;
        byte[] buf = new byte[64];
        uint size = (uint)buf.Length;
        int status = NtQueryWnfStateData(ref name, IntPtr.Zero, IntPtr.Zero, out uint stamp, buf, ref size);
        string hex = BitConverter.ToString(buf, 0, (int)Math.Min(size, (uint)buf.Length));
        Console.WriteLine($"wnf-quiethours-profile: status=0x{status:X8} stamp={stamp} size={size} data={hex}");
    }
}

// Undocumented COM: the settings object Windows' own quick setting uses.
[ComImport, Guid("6bff4732-81ec-4ffb-ae67-b6c1bc29631f"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
internal interface IQuietHoursSettings
{
    [PreserveSig] int get_UserSelectedProfile(out IntPtr profileId);
    [PreserveSig] int put_UserSelectedProfile([MarshalAs(UnmanagedType.LPWStr)] string profileId);
}

internal static class QuietHours
{
    private static readonly Guid Clsid = new Guid("f53321fa-34f8-4b7f-b9a3-361877cb94cf");

    private static IQuietHoursSettings Create()
    {
        Type t = Type.GetTypeFromCLSID(Clsid, true);
        return (IQuietHoursSettings)Activator.CreateInstance(t);
    }

    public static void Get()
    {
        try
        {
            IQuietHoursSettings s = Create();
            int hr = s.get_UserSelectedProfile(out IntPtr p);
            string id = hr == 0 && p != IntPtr.Zero ? Marshal.PtrToStringUni(p) : "";
            Console.WriteLine($"quiethours-com-get: hr=0x{hr:X8} profile={id}");
        }
        catch (Exception e)
        {
            Console.WriteLine($"quiethours-com-get: error {e.GetType().Name} 0x{e.HResult:X8} {e.Message}");
        }
    }

    public static int Set(string profile)
    {
        IQuietHoursSettings s = Create();
        int hr = s.put_UserSelectedProfile(profile);
        Console.WriteLine($"quiethours-com-set: profile={profile} hr=0x{hr:X8}");
        return hr == 0 ? 0 : 1;
    }
}

// Documented WinRT: Windows.UI.Shell.FocusSessionManager.
internal static class Focus
{
    public static void Read()
    {
        try
        {
            bool supported = Windows.UI.Shell.FocusSessionManager.IsSupported;
            Console.WriteLine($"focussession-supported: {supported}");
            if (supported)
            {
                var m = Windows.UI.Shell.FocusSessionManager.GetDefault();
                Console.WriteLine($"focussession-active: {m.IsFocusActive}");
            }
        }
        catch (Exception e)
        {
            Console.WriteLine($"focussession: error {e.GetType().Name} 0x{e.HResult:X8} {e.Message}");
        }
    }

    public static int Start()
    {
        var m = Windows.UI.Shell.FocusSessionManager.GetDefault();
        var session = m.TryStartFocusSession();
        Console.WriteLine($"focussession-start: session={(session == null ? "null" : session.Id)} active={m.IsFocusActive}");
        return session == null ? 1 : 0;
    }

    public static int Stop()
    {
        var m = Windows.UI.Shell.FocusSessionManager.GetDefault();
        m.DeactivateFocus();
        Console.WriteLine($"focussession-stop: active={m.IsFocusActive}");
        return 0;
    }
}

// Undocumented: night light keeps its state in a CloudStore blob.
internal static class Night
{
    public static void Read()
    {
        Registry2.DumpCloudStore("bluelightreduction");
    }
}

// Documented: the full-screen magnifier's colour matrix (magnification.h).
internal static class Mag
{
    [DllImport("Magnification.dll")]
    private static extern bool MagInitialize();

    [DllImport("Magnification.dll")]
    private static extern bool MagSetFullscreenColorEffect(float[] effect);

    [DllImport("Magnification.dll")]
    private static extern bool MagGetFullscreenColorEffect([Out] float[] effect);

    // A warm tint: red kept, green 85%, blue 60%.
    private static readonly float[] Warm =
    {
        1f, 0f, 0f, 0f, 0f,
        0f, 0.85f, 0f, 0f, 0f,
        0f, 0f, 0.6f, 0f, 0f,
        0f, 0f, 0f, 1f, 0f,
        0f, 0f, 0f, 0f, 1f,
    };

    public static int Hold(int seconds)
    {
        bool init = MagInitialize();
        Console.WriteLine($"mag-init: {init} lasterror={Marshal.GetLastWin32Error()}");
        bool set = MagSetFullscreenColorEffect(Warm);
        Console.WriteLine($"mag-set-warm: {set}");
        Console.Out.Flush();
        // Exit without MagUninitialize: the script kills this process, the
        // way a crash would end it, and then looks at the screen.
        Thread.Sleep(seconds * 1000);
        return set ? 0 : 1;
    }

    public static int Get()
    {
        bool init = MagInitialize();
        float[] e = new float[25];
        bool ok = MagGetFullscreenColorEffect(e);
        Console.WriteLine($"mag-get: init={init} ok={ok} diag={e[0]},{e[6]},{e[12]},{e[18]},{e[24]}");
        return ok ? 0 : 1;
    }
}

// Documented, discouraged: SetDeviceGammaRamp (wingdi.h).
internal static class Gamma
{
    [DllImport("user32.dll")] private static extern IntPtr GetDC(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern int ReleaseDC(IntPtr hwnd, IntPtr dc);
    [DllImport("gdi32.dll")] private static extern bool GetDeviceGammaRamp(IntPtr dc, ushort[] ramp);
    [DllImport("gdi32.dll")] private static extern bool SetDeviceGammaRamp(IntPtr dc, ushort[] ramp);

    public static int Try()
    {
        IntPtr dc = GetDC(IntPtr.Zero);
        ushort[] before = new ushort[768];
        bool got = GetDeviceGammaRamp(dc, before);
        ushort[] warm = new ushort[768];
        for (int i = 0; i < 256; i++)
        {
            int v = i * 257;
            warm[i] = (ushort)v;
            warm[256 + i] = (ushort)(v * 0.85);
            warm[512 + i] = (ushort)(v * 0.6);
        }
        bool set = SetDeviceGammaRamp(dc, warm);
        ushort[] after = new ushort[768];
        GetDeviceGammaRamp(dc, after);
        bool restored = got && SetDeviceGammaRamp(dc, before);
        ReleaseDC(IntPtr.Zero, dc);
        Console.WriteLine($"gamma: get={got} set={set} blue255-after={after[767]} (asked {warm[767]}) restored={restored}");
        return 0;
    }
}

// Documented COM: start a packaged app by its AUMID, the way the shell does.
[ComImport, Guid("2e941141-7f97-4756-ba1d-9decde894a3d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
internal interface IApplicationActivationManager
{
    [PreserveSig] int ActivateApplication([MarshalAs(UnmanagedType.LPWStr)] string aumid, [MarshalAs(UnmanagedType.LPWStr)] string arguments, int options, out uint processId);
}

internal static class Activation
{
    public static int Start(string aumid, string arguments)
    {
        Type t = Type.GetTypeFromCLSID(new Guid("45BA127D-10A8-46EA-8AB7-56EA9078943C"), true);
        var m = (IApplicationActivationManager)Activator.CreateInstance(t);
        int hr = m.ActivateApplication(aumid, arguments, 0, out uint pid);
        Console.WriteLine($"activate: aumid={aumid} hr=0x{hr:X8} pid={pid}");
        return hr == 0 ? 0 : 1;
    }
}

// Runs a command line the way a standard user would: a restricted copy of
// this process's token with the Administrators group deny-only, no admin
// privileges, and medium integrity. The runner's own account is an admin
// with UAC off, so nothing else on it runs like a normal user's app.
internal static class Medium
{
    private const uint TokenDuplicate = 0x0002, TokenQuery = 0x0008, TokenAssignPrimary = 0x0001, TokenAdjustDefault = 0x0080;
    private const uint DisableMaxPrivilege = 0x1, LuaToken = 0x4;
    private const int TokenIntegrityLevel = 25;

    [StructLayout(LayoutKind.Sequential)]
    private struct SidAndAttributes { public IntPtr Sid; public uint Attributes; }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct StartupInfo
    {
        public int cb; public string lpReserved; public string lpDesktop; public string lpTitle;
        public int dwX, dwY, dwXSize, dwYSize, dwXCountChars, dwYCountChars, dwFillAttribute, dwFlags;
        public short wShowWindow, cbReserved2; public IntPtr lpReserved2, hStdInput, hStdOutput, hStdError;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct ProcessInformation { public IntPtr hProcess, hThread; public int dwProcessId, dwThreadId; }

    [DllImport("advapi32.dll", SetLastError = true)] private static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("kernel32.dll")] private static extern IntPtr GetCurrentProcess();
    [DllImport("advapi32.dll", SetLastError = true)] private static extern bool CreateRestrictedToken(IntPtr token, uint flags, uint disableCount, SidAndAttributes[] disable, uint deleteCount, IntPtr delete, uint restrictCount, IntPtr restrict, out IntPtr newToken);
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)] private static extern bool ConvertStringSidToSidW(string sid, out IntPtr psid);
    [DllImport("advapi32.dll", SetLastError = true)] private static extern bool SetTokenInformation(IntPtr token, int cls, IntPtr info, int length);
    [DllImport("advapi32.dll")] private static extern int GetLengthSid(IntPtr sid);
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)] private static extern bool CreateProcessAsUserW(IntPtr token, string app, StringBuilder cmd, IntPtr pa, IntPtr ta, bool inherit, uint flags, IntPtr env, string dir, ref StartupInfo si, out ProcessInformation pi);
    [DllImport("kernel32.dll")] private static extern uint WaitForSingleObject(IntPtr h, uint ms);
    [DllImport("kernel32.dll")] private static extern bool GetExitCodeProcess(IntPtr h, out uint code);

    public static int Run(string commandLine)
    {
        if (!OpenProcessToken(GetCurrentProcess(), TokenDuplicate | TokenQuery | TokenAssignPrimary | TokenAdjustDefault, out IntPtr token))
            return Fail("OpenProcessToken");
        ConvertStringSidToSidW("S-1-5-32-544", out IntPtr admins);
        var disable = new[] { new SidAndAttributes { Sid = admins, Attributes = 0 } };
        if (!CreateRestrictedToken(token, DisableMaxPrivilege | LuaToken, 1, disable, 0, IntPtr.Zero, 0, IntPtr.Zero, out IntPtr restricted))
            return Fail("CreateRestrictedToken");
        ConvertStringSidToSidW("S-1-16-8192", out IntPtr medium);
        // TOKEN_MANDATORY_LABEL: SID_AND_ATTRIBUTES with SE_GROUP_INTEGRITY.
        int size = Marshal.SizeOf<SidAndAttributes>() + GetLengthSid(medium);
        IntPtr label = Marshal.AllocHGlobal(size);
        Marshal.StructureToPtr(new SidAndAttributes { Sid = medium, Attributes = 0x20 }, label, false);
        if (!SetTokenInformation(restricted, TokenIntegrityLevel, label, size))
            return Fail("SetTokenInformation");
        var si = new StartupInfo { cb = Marshal.SizeOf<StartupInfo>(), lpDesktop = @"winsta0\default" };
        if (!CreateProcessAsUserW(restricted, null, new StringBuilder(commandLine), IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref si, out ProcessInformation pi))
            return Fail("CreateProcessAsUser");
        WaitForSingleObject(pi.hProcess, 0xFFFFFFFF);
        GetExitCodeProcess(pi.hProcess, out uint code);
        return (int)code;
    }

    private static int Fail(string what)
    {
        Console.WriteLine($"medium: {what} failed, error {Marshal.GetLastWin32Error()}");
        return 1;
    }
}

// The notification listener's change event, without package identity.
internal static class Listen
{
    public static int Run(int seconds)
    {
        var l = Windows.UI.Notifications.Management.UserNotificationListener.Current;
        Console.WriteLine($"listen-access: {l.GetAccessStatus()}");
        int events = 0;
        try
        {
            l.NotificationChanged += (sender, e) =>
            {
                Interlocked.Increment(ref events);
                Console.WriteLine($"listen-event: {e.ChangeKind} id={e.UserNotificationId}");
            };
            Console.WriteLine("listen-subscribed: yes");
        }
        catch (Exception e)
        {
            Console.WriteLine($"listen-subscribed: error 0x{e.HResult:X8} {e.Message}");
        }
        var kinds = Windows.UI.Notifications.NotificationKinds.Toast;
        Console.WriteLine($"listen-count-start: {l.GetNotificationsAsync(kinds).AsTask().GetAwaiter().GetResult().Count}");
        Console.Out.Flush();
        Thread.Sleep(seconds * 1000);
        Console.WriteLine($"listen-count-end: {l.GetNotificationsAsync(kinds).AsTask().GetAwaiter().GetResult().Count} events={events}");
        return 0;
    }
}

// Who this process runs as: admin or not, and its integrity level.
internal static class Token
{
    [DllImport("advapi32.dll", SetLastError = true)] private static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("kernel32.dll")] private static extern IntPtr GetCurrentProcess();
    [DllImport("advapi32.dll", SetLastError = true)] private static extern bool GetTokenInformation(IntPtr token, int cls, IntPtr info, int length, out int returned);
    [DllImport("advapi32.dll")] private static extern IntPtr GetSidSubAuthority(IntPtr sid, uint index);
    [DllImport("advapi32.dll")] private static extern IntPtr GetSidSubAuthorityCount(IntPtr sid);

    public static void Report()
    {
        var id = System.Security.Principal.WindowsIdentity.GetCurrent();
        bool admin = new System.Security.Principal.WindowsPrincipal(id).IsInRole(System.Security.Principal.WindowsBuiltInRole.Administrator);
        uint level = 0;
        if (OpenProcessToken(GetCurrentProcess(), 0x0008, out IntPtr token))
        {
            IntPtr buf = Marshal.AllocHGlobal(256);
            if (GetTokenInformation(token, 25, buf, 256, out _))
            {
                IntPtr sid = Marshal.ReadIntPtr(buf);
                int count = Marshal.ReadByte(GetSidSubAuthorityCount(sid));
                level = (uint)Marshal.ReadInt32(GetSidSubAuthority(sid, (uint)(count - 1)));
            }
        }
        string name = level switch { 0x1000 => "Low", 0x2000 => "Medium", 0x2100 => "Medium Plus", 0x3000 => "High", 0x4000 => "System", _ => "?" };
        Console.WriteLine($"token: user={id.Name} admin={admin} integrity=0x{level:X} {name}");
    }
}

// Package identity and the notification listener.
internal static class Identity
{
    public static int ToFile(string path)
    {
        var w = new System.IO.StringWriter();
        TextWriter old = Console.Out;
        Console.SetOut(w);
        Report();
        Console.SetOut(old);
        System.IO.File.WriteAllText(path, w.ToString());
        return 0;
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetCurrentPackageFullName(ref int length, StringBuilder name);

    public static void Report()
    {
        int len = 256;
        var sb = new StringBuilder(len);
        int rc = GetCurrentPackageFullName(ref len, sb);
        // 15700 is APPMODEL_ERROR_NO_PACKAGE.
        Console.WriteLine($"identity: rc={rc} package={(rc == 0 ? sb.ToString() : "none")}");
        try
        {
            var l = Windows.UI.Notifications.Management.UserNotificationListener.Current;
            var status = l.GetAccessStatus();
            Console.WriteLine($"listener-access: {status}");
            if (status == Windows.UI.Notifications.Management.UserNotificationListenerAccessStatus.Allowed)
            {
                var list = l.GetNotificationsAsync(Windows.UI.Notifications.NotificationKinds.Toast).AsTask().GetAwaiter().GetResult();
                Console.WriteLine($"listener-notifications: {list.Count}");
                foreach (var n in list)
                {
                    var binding = n.Notification.Visual.GetBinding(Windows.UI.Notifications.KnownNotificationBindings.ToastGeneric);
                    string text = binding == null ? "" : string.Join(" / ", System.Linq.Enumerable.Select(binding.GetTextElements(), t => t.Text));
                    Console.WriteLine($"listener-notification: app={n.AppInfo.DisplayInfo.DisplayName} text={text}");
                }
            }
        }
        catch (Exception e)
        {
            Console.WriteLine($"listener-access: error {e.GetType().Name} 0x{e.HResult:X8} {e.Message}");
        }
    }
}

internal static class Registry2
{
    public static void DumpValues(string path, string label)
    {
        using RegistryKey k = Registry.CurrentUser.OpenSubKey(path);
        if (k == null) { Console.WriteLine($"{label}: missing"); return; }
        foreach (string n in k.GetValueNames())
        {
            Console.WriteLine($"{label}: {n}={Show(k.GetValue(n))}");
        }
    }

    // CloudStore keys whose names match, with each key's Data blob in hex.
    public static void DumpCloudStore(string pattern)
    {
        const string root = @"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current";
        using RegistryKey k = Registry.CurrentUser.OpenSubKey(root);
        if (k == null) { Console.WriteLine("cloudstore: missing"); return; }
        var re = new System.Text.RegularExpressions.Regex(pattern, System.Text.RegularExpressions.RegexOptions.IgnoreCase);
        int n = 0;
        foreach (string sub in k.GetSubKeyNames())
        {
            if (!re.IsMatch(sub)) continue;
            n++;
            using RegistryKey s = k.OpenSubKey(sub);
            DumpTree(s, sub);
        }
        Console.WriteLine($"cloudstore-matches[{pattern}]: {n}");
    }

    private static void DumpTree(RegistryKey k, string label)
    {
        if (k == null) return;
        foreach (string v in k.GetValueNames())
        {
            Console.WriteLine($"cloudstore: {label} {v}={Show(k.GetValue(v))}");
        }
        foreach (string sub in k.GetSubKeyNames())
        {
            using RegistryKey s = k.OpenSubKey(sub);
            DumpTree(s, label + "\\" + sub);
        }
    }

    private static string Show(object v) => v switch
    {
        byte[] b => "hex:" + BitConverter.ToString(b, 0, Math.Min(b.Length, 96)) + (b.Length > 96 ? $"..({b.Length})" : ""),
        null => "null",
        _ => v.ToString(),
    };
}
