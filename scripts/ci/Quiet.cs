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
        static IQuietHoursSettings Make() {
            return (IQuietHoursSettings)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("f53321fa-34f8-4b7f-b9a3-361877cb94cf"), true));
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
        public static void Set(string profile) {
            var quiet = Make();
            try {
                int hr = quiet.put_UserSelectedProfile(profile);
                if (hr != 0) { throw new COMException("put_UserSelectedProfile", hr); }
            } finally {
                Marshal.FinalReleaseComObject(quiet);
            }
        }
    }
}
