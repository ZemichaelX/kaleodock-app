// What has the keyboard and what is under the pointer, looked at every
// millisecond from a thread of its own, so that asking changes nothing in
// what is tested. Only class names, process names and places are kept,
// never a title.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

namespace KaleoCi
{
    public sealed class KeyWatch : IDisposable
    {
        [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
        [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
        [StructLayout(LayoutKind.Sequential)]
        struct GUITHREADINFO
        {
            public int cbSize; public int flags;
            public IntPtr hwndActive, hwndFocus, hwndCapture, hwndMenuOwner, hwndMoveSize, hwndCaret;
            public RECT rcCaret;
        }
        [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref GUITHREADINFO info);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder text, int max);
        [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT point);
        [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT point);
        [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flags);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
        [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr hwnd, out RECT box);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
        [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
        [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint ms);
        [DllImport("winmm.dll")] static extern uint timeEndPeriod(uint ms);

        readonly List<string> lines = new List<string>();
        readonly Thread thread;
        readonly IntPtr menu;
        volatile bool stop;

        // `menu` is the popups' window, whose place is followed too.
        public KeyWatch(IntPtr menu)
        {
            this.menu = menu;
            thread = new Thread(Run) { IsBackground = true, Priority = ThreadPriority.AboveNormal };
            thread.Start();
        }

        public static string Name(IntPtr hwnd)
        {
            if (hwnd == IntPtr.Zero) return "none";
            var text = new StringBuilder(128);
            GetClassNameW(hwnd, text, 128);
            uint pid;
            GetWindowThreadProcessId(hwnd, out pid);
            string process = "?";
            try { using (var found = Process.GetProcessById((int)pid)) process = found.ProcessName; } catch (Exception) { }
            RECT r;
            GetWindowRect(hwnd, out r);
            return "0x" + hwnd.ToInt64().ToString("X") + " '" + text + "' of " + process + " at " + r.Left + "," + r.Top + "-" + r.Right + "," + r.Bottom;
        }

        public static POINT Pointer() { POINT p; GetCursorPos(out p); return p; }
        public static IntPtr Under() { return WindowFromPoint(Pointer()); }
        public static IntPtr Root(IntPtr hwnd) { return GetAncestor(hwnd, 2); }

        // The part of the window that shows. 0 is either no clip or one that
        // is being changed just then: a 0 that stays is a window without one.
        static string Clip(IntPtr hwnd)
        {
            RECT box;
            int kind = GetWindowRgnBox(hwnd, out box);
            return ", clip " + kind + (kind > 1 ? " " + box.Left + "," + box.Top + "-" + box.Right + "," + box.Bottom : "");
        }

        void Say(string what) { lock (lines) lines.Add(DateTime.UtcNow.ToString("HH:mm:ss.fff") + " " + what); }

        void Run()
        {
            timeBeginPeriod(1);
            IntPtr front = new IntPtr(-1), focus = new IntPtr(-1), under = new IntPtr(-1);
            var place = "";
            bool down = false;
            while (!stop)
            {
                var nowFront = GetForegroundWindow();
                if (nowFront != front) { front = nowFront; Say("in front: " + Name(front)); }
                uint pid;
                var info = new GUITHREADINFO();
                info.cbSize = Marshal.SizeOf(typeof(GUITHREADINFO));
                if (front != IntPtr.Zero && GetGUIThreadInfo(GetWindowThreadProcessId(front, out pid), ref info) && info.hwndFocus != focus)
                {
                    focus = info.hwndFocus;
                    Say("keyboard: " + Name(focus));
                }
                var nowUnder = Under();
                if (nowUnder != under) { under = nowUnder; var p = Pointer(); Say("under the pointer (" + p.X + "," + p.Y + "): " + Name(under) + ", top window 0x" + Root(under).ToInt64().ToString("X")); }
                if (menu != IntPtr.Zero)
                {
                    RECT r;
                    GetWindowRect(menu, out r);
                    var now = (IsWindowVisible(menu) ? "shown" : "hidden") + " at " + r.Left + "," + r.Top + "-" + r.Right + "," + r.Bottom + Clip(menu);
                    if (now != place) { place = now; Say("popups' window 0x" + menu.ToInt64().ToString("X") + " " + now); }
                }
                bool nowDown = (GetAsyncKeyState(1) & 0x8000) != 0;
                if (nowDown != down) { down = nowDown; var p = Pointer(); Say("left button " + (down ? "down" : "up") + " at " + p.X + "," + p.Y); }
                Thread.Sleep(1);
            }
            timeEndPeriod(1);
        }

        public void Mark(string what) { Say("-- " + what); }

        public string[] Stop()
        {
            stop = true;
            thread.Join();
            lock (lines) return lines.ToArray();
        }

        public void Dispose() { stop = true; }
    }
}
