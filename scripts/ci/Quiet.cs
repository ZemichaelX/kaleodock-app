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
        // Server): CO_E_SERVER_EXEC_FAILURE. It can also be gone for a
        // moment while it restarts: RPC_S_SERVER_UNAVAILABLE, seen right
        // after a helper's switch (quiet-stall run 50962061019). A few
        // tries, a second apart.
        // And it can go while a call is on its way to it: RPC_S_CALL_FAILED
        // and RPC_S_CALL_FAILED_DNE ("The remote procedure call failed and
        // did not execute", wave run 51625089853, in a read 36 ms after the
        // dock's own switch had gone through).
        static bool Passing(int hr) {
            return hr == unchecked((int)0x80080005) || hr == unchecked((int)0x800706BA)
                || hr == unchecked((int)0x800706BE) || hr == unchecked((int)0x800706BF);
        }
        // The server can also go between making the object and asking it
        // for the interface: the cast then fails with the same codes,
        // wrapped as an InvalidCastException (DND run 51451010525,
        // 0x800706BA, right after a 120 s wait for Windows). So the
        // interface is asked for here, where its code can be read.
        static IQuietHoursSettings Make() {
            var type = Type.GetTypeFromCLSID(new Guid("f53321fa-34f8-4b7f-b9a3-361877cb94cf"), true);
            for (int attempt = 1; ; attempt++) {
                int hr;
                try {
                    object made = Activator.CreateInstance(type);
                    IntPtr unknown = Marshal.GetIUnknownForObject(made);
                    try {
                        Guid iid = typeof(IQuietHoursSettings).GUID;
                        IntPtr asked;
                        hr = Marshal.QueryInterface(unknown, in iid, out asked);
                        if (hr == 0) {
                            Marshal.Release(asked);
                            return (IQuietHoursSettings)made;
                        }
                    } finally {
                        Marshal.Release(unknown);
                    }
                    Marshal.ReleaseComObject(made);
                } catch (COMException e) {
                    hr = e.HResult;
                }
                if (!Passing(hr) || attempt >= 4) { Marshal.ThrowExceptionForHR(hr); }
                Console.WriteLine("  (Windows' quiet-hours server didn't answer, 0x" + hr.ToString("x8") + ", try " + attempt + ")");
                System.Threading.Thread.Sleep(1000);
            }
        }
        // Each object is let go at once: the checks poll for seconds, and
        // objects left for the garbage collector would pile up in the
        // shell's quiet-hours server.
        //
        // The call itself is asked again where the server went under it:
        // the same few tries a second apart as for making the object. What
        // is left after them, or after Make's own tries, is this script's
        // own trouble with Windows, never what Kaleo did, and it is thrown
        // as that (QuietUnreadable) so a check can tell the two apart.
        static T Asking<T>(string what, Func<IQuietHoursSettings, T> call) {
            for (int attempt = 1; ; attempt++) {
                IQuietHoursSettings quiet;
                try {
                    quiet = Make();
                } catch (COMException e) {
                    if (Passing(e.HResult)) { throw new QuietUnreadable(what, e.HResult); }
                    throw;
                }
                int hr;
                try {
                    return call(quiet);
                } catch (COMException e) {
                    hr = e.HResult;
                } catch (InvalidCastException e) {
                    hr = e.HResult;
                } finally {
                    Marshal.FinalReleaseComObject(quiet);
                }
                if (!Passing(hr)) { Marshal.ThrowExceptionForHR(hr); }
                if (attempt >= 4) { throw new QuietUnreadable(what, hr); }
                Console.WriteLine("  (Windows' quiet-hours server went during " + what + ", 0x" + hr.ToString("x8") + ", try " + attempt + ")");
                System.Threading.Thread.Sleep(1000);
            }
        }
        public static string Get() {
            return Asking("this script's read", quiet => {
                IntPtr p;
                int hr = quiet.get_UserSelectedProfile(out p);
                if (hr != 0) { throw new COMException("get_UserSelectedProfile", hr); }
                string profile = Marshal.PtrToStringUni(p);
                Marshal.FreeCoTaskMem(p);
                return profile;
            });
        }
        public static void Set(string profile) {
            Asking("this script's switch", quiet => {
                int hr = quiet.put_UserSelectedProfile(profile);
                if (hr != 0) { throw new COMException("put_UserSelectedProfile", hr); }
                return true;
            });
        }
    }
    // This script could not ask Windows itself, after every try: nothing
    // about Kaleo was judged by it.
    public class QuietUnreadable : Exception {
        public QuietUnreadable(string what, int hr)
            : base("Windows' quiet-hours server did not answer " + what + " (0x" + hr.ToString("x8") + ")") { }
    }
}
