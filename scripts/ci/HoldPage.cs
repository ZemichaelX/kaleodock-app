// Holds the browser's thread still while a panel opens, as a browser does
// that is busy (panel-keyboard.ps1, KD-334). The page of every window of
// ours belongs to that thread, and giving a window the keyboard used to
// wait for it on the dock's own thread.
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;

namespace KaleoCi
{
    public sealed class HoldPage
    {
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string cls, string name);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint processId);
        delegate bool EnumProc(IntPtr hwnd, IntPtr data);
        [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumProc proc, IntPtr data);
        [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenThread(uint access, bool inherit, uint id);
        [DllImport("kernel32.dll")] static extern uint SuspendThread(IntPtr thread);
        [DllImport("kernel32.dll")] static extern uint ResumeThread(IntPtr thread);
        [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);

        const uint THREAD_SUSPEND_RESUME = 0x0002;
        readonly Thread work;
        // What it did, for the log: "held 1500 ms", or why not.
        public string Did { get; private set; } = "nothing";
        public bool Held { get; private set; }

        // As soon as the window called `title` is on screen, its page's
        // thread stands still for `ms`.
        public HoldPage(string title, int ms)
        {
            work = new Thread(() => Run(title, ms)) { IsBackground = true, Priority = ThreadPriority.Highest };
            work.Start();
        }

        public void Wait() => work.Join();

        void Run(string title, int ms)
        {
            var clock = Stopwatch.StartNew();
            IntPtr hwnd;
            while ((hwnd = FindWindowW(null, title)) == IntPtr.Zero || !IsWindowVisible(hwnd))
            {
                if (clock.ElapsedMilliseconds > 10000) { Did = "the window never came"; return; }
                Thread.Yield();
            }
            uint owner;
            uint ours = GetWindowThreadProcessId(hwnd, out owner);
            uint page = 0;
            // A window is listed before the ones inside it: the page's own
            // comes before the graphics process's, which is inside it.
            EnumChildWindows(hwnd, (child, data) =>
            {
                uint process;
                uint thread = GetWindowThreadProcessId(child, out process);
                if (thread == 0 || thread == ours) return true;
                page = thread;
                return false;
            }, IntPtr.Zero);
            if (page == 0) { Did = "no window of the browser's in it"; return; }
            IntPtr handle = OpenThread(THREAD_SUSPEND_RESUME, false, page);
            if (handle == IntPtr.Zero) { Did = "the browser's thread could not be opened: " + Marshal.GetLastWin32Error(); return; }
            try
            {
                if (SuspendThread(handle) == uint.MaxValue) { Did = "the browser's thread could not be held"; return; }
                try { Thread.Sleep(ms); }
                finally { ResumeThread(handle); }
                Held = true;
                Did = "held the browser's thread for " + ms + " ms";
            }
            finally { CloseHandle(handle); }
        }
    }
}
