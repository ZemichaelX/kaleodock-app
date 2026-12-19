// Windows' quiet-hours setting (Do Not Disturb), read and set the way
// Windows' own button does, for the CI scripts. See
// docs/research-system-features.md.
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
    [ComImport, Guid("6bff4732-81ec-4ffb-ae67-b6c1bc29631f"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface IQuietHoursSettings {
        [PreserveSig] int get_UserSelectedProfile(out IntPtr profile);
        [PreserveSig] int put_UserSelectedProfile([MarshalAs(UnmanagedType.LPWStr)] string profile);
    }
    public static class Quiet {
        // The object's server can fail to start on this runner (Windows
        // Server): CO_E_SERVER_EXEC_FAILURE. A few tries, a second apart.
        static IQuietHoursSettings Make() {
            var type = Type.GetTypeFromCLSID(new Guid("f53321fa-34f8-4b7f-b9a3-361877cb94cf"), true);
            for (int attempt = 1; ; attempt++) {
                try {
                    return (IQuietHoursSettings)Activator.CreateInstance(type);
                } catch (COMException e) when (e.HResult == unchecked((int)0x80080005) && attempt < 4) {
                    Console.WriteLine("  (Windows' quiet-hours server didn't start, try " + attempt + ")");
                    System.Threading.Thread.Sleep(1000);
                }
            }
        }
        // Each object is let go at once: the checks poll for seconds, and
        // objects left for the garbage collector would pile up in the
        // shell's quiet-hours server.
        public static string Get() {
            var quiet = Make();
            try {
                IntPtr p;
                int hr = quiet.get_UserSelectedProfile(out p);
                if (hr != 0) { throw new COMException("get_UserSelectedProfile", hr); }
                string profile = Marshal.PtrToStringUni(p);
                Marshal.FreeCoTaskMem(p);
                return profile;
            } finally {
                Marshal.FinalReleaseComObject(quiet);
            }
        }
        // Like Windows' own button, which lives in the long-lived shell: the
        // object is held for a few seconds after the change. A caller that
        // lets go at once can leave Windows unable to start the object for
        // new processes for about two minutes (the watchdog's quiet_call).
        public static void Set(string profile) { Set(profile, 5000); }
        // The probe's "let go at once" case (quiet-stall.ps1).
        public static void SetAndDrop(string profile) { Set(profile, 0); }
        static void Set(string profile, int holdMs) {
            var quiet = Make();
            try {
                int hr = quiet.put_UserSelectedProfile(profile);
                if (hr != 0) { throw new COMException("put_UserSelectedProfile", hr); }
                if (holdMs > 0) { System.Threading.Thread.Sleep(holdMs); }
            } finally {
                Marshal.FinalReleaseComObject(quiet);
            }
        }
    }
}
