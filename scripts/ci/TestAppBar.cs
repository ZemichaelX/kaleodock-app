// A bar of the CI's own on the top edge, registered with Windows the way a
// docked toolbar is (SHAppBarMessage), so the work area changes as it comes
// and changes back as it goes (dock-first.ps1, KD-513). Its window lives on
// a thread of its own that answers Windows' messages until Dispose.
using System;
using System.Runtime.InteropServices;
using System.Threading;

namespace KaleoCi
{
    public sealed class TestAppBar : IDisposable
    {
        [StructLayout(LayoutKind.Sequential)]
        public struct RECT { public int Left, Top, Right, Bottom; }

        [StructLayout(LayoutKind.Sequential)]
        struct APPBARDATA
        {
            public uint cbSize;
            public IntPtr hWnd;
            public uint uCallbackMessage;
            public uint uEdge;
            public RECT rc;
            public IntPtr lParam;
        }

        [StructLayout(LayoutKind.Sequential)]
        struct MSG
        {
            public IntPtr hwnd;
            public uint message;
            public IntPtr wParam;
            public IntPtr lParam;
            public uint time;
            public int x;
            public int y;
        }

        [DllImport("shell32.dll")]
        static extern UIntPtr SHAppBarMessage(uint msg, ref APPBARDATA data);

        [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern IntPtr CreateWindowExW(uint exStyle, string className, string name, uint style,
            int x, int y, int width, int height, IntPtr parent, IntPtr menu, IntPtr instance, IntPtr param);

        [DllImport("user32.dll")]
        static extern bool DestroyWindow(IntPtr hwnd);

        [DllImport("user32.dll")]
        static extern bool MoveWindow(IntPtr hwnd, int x, int y, int width, int height, bool repaint);

        [DllImport("user32.dll")]
        static extern bool ShowWindow(IntPtr hwnd, int show);

        [DllImport("user32.dll")]
        static extern int GetMessageW(out MSG msg, IntPtr hwnd, uint min, uint max);

        [DllImport("user32.dll")]
        static extern bool TranslateMessage(ref MSG msg);

        [DllImport("user32.dll")]
        static extern IntPtr DispatchMessageW(ref MSG msg);

        [DllImport("user32.dll")]
        static extern bool PostThreadMessageW(uint thread, uint msg, IntPtr wParam, IntPtr lParam);

        [DllImport("kernel32.dll")]
        static extern uint GetCurrentThreadId();

        [DllImport("user32.dll")]
        static extern int GetSystemMetrics(int index);

        [DllImport("user32.dll")]
        static extern bool SystemParametersInfoW(uint action, uint param, ref RECT value, uint winIni);

        const uint WS_POPUP = 0x80000000;
        const uint WS_EX_TOOLWINDOW = 0x80;
        const uint WS_EX_NOACTIVATE = 0x08000000;
        const uint ABM_NEW = 0, ABM_REMOVE = 1, ABM_QUERYPOS = 2, ABM_SETPOS = 3;
        const uint ABE_TOP = 1;
        const uint WM_QUIT = 0x12;
        const int SW_SHOWNOACTIVATE = 4;
        const uint SPI_GETWORKAREA = 0x30;

        readonly Thread thread;
        readonly ManualResetEventSlim ready = new ManualResetEventSlim();
        readonly int height;
        uint threadId;

        /// <summary>Whether Windows took the bar.</summary>
        public bool Registered { get; private set; }
        /// <summary>Why it didn't, when it didn't.</summary>
        public string Error { get; private set; }

        /// <summary>The primary screen's work area now.</summary>
        public static RECT WorkArea()
        {
            var area = new RECT();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, ref area, 0);
            return area;
        }

        /// <summary>Puts a bar <paramref name="height"/> pixels tall on the top edge.</summary>
        public TestAppBar(int height)
        {
            this.height = height;
            thread = new Thread(Run) { IsBackground = true, Name = "test-appbar" };
            thread.Start();
            if (!ready.Wait(5000)) Error = "the bar's thread didn't answer in 5 s";
        }

        void Run()
        {
            threadId = GetCurrentThreadId();
            // A static control's class needs no registering; the bar's look
            // doesn't matter, only the room Windows keeps for it.
            IntPtr hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, "STATIC", "Kaleo CI test bar",
                WS_POPUP, 0, 0, 0, 0, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
            if (hwnd == IntPtr.Zero)
            {
                Error = "no window for the bar (error " + Marshal.GetLastWin32Error() + ")";
                ready.Set();
                return;
            }
            var data = new APPBARDATA();
            data.cbSize = (uint)Marshal.SizeOf(data);
            data.hWnd = hwnd;
            data.uCallbackMessage = 0x8000 + 0x51;
            if (SHAppBarMessage(ABM_NEW, ref data) == UIntPtr.Zero)
            {
                Error = "Windows refused the bar (ABM_NEW)";
                DestroyWindow(hwnd);
                ready.Set();
                return;
            }
            data.uEdge = ABE_TOP;
            data.rc.Left = 0;
            data.rc.Top = 0;
            data.rc.Right = GetSystemMetrics(0);
            data.rc.Bottom = height;
            SHAppBarMessage(ABM_QUERYPOS, ref data);
            data.rc.Bottom = data.rc.Top + height;
            SHAppBarMessage(ABM_SETPOS, ref data);
            MoveWindow(hwnd, data.rc.Left, data.rc.Top, data.rc.Right - data.rc.Left, height, true);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Registered = true;
            ready.Set();
            MSG msg;
            while (GetMessageW(out msg, IntPtr.Zero, 0, 0) > 0)
            {
                TranslateMessage(ref msg);
                DispatchMessageW(ref msg);
            }
            SHAppBarMessage(ABM_REMOVE, ref data);
            DestroyWindow(hwnd);
        }

        /// <summary>Takes the bar away; the work area is whole again.</summary>
        public void Dispose()
        {
            if (threadId != 0) PostThreadMessageW(threadId, WM_QUIT, IntPtr.Zero, IntPtr.Zero);
            thread.Join(5000);
            ready.Dispose();
        }
    }
}
