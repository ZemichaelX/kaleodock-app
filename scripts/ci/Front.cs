// Which window was in front, and when it changed, for edit-dock.ps1: a panel
// that closes "because another app came forward" says nothing of which one
// (KD-628). It is looked at every millisecond or two on a thread of its own,
// and Windows tells of every change too, so also of one that was over between
// two looks. Nothing at all in front is a change as well: Windows says so
// while the front goes from one window to the next.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

namespace KaleoCi
{
    public sealed class Front : IDisposable
    {
        delegate void Told(IntPtr hook, uint what, IntPtr hwnd, int thing, int child, uint thread, uint time);
        [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr Hwnd; public uint Message; public IntPtr W, L; public uint Time; public int X, Y; }
        [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int max);
        [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint which);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint process);
        [DllImport("user32.dll")] static extern IntPtr SetWinEventHook(uint from, uint to, IntPtr module, Told told, uint process, uint thread, uint flags);
        [DllImport("user32.dll")] static extern bool UnhookWinEvent(IntPtr hook);
        [DllImport("user32.dll")] static extern bool PeekMessageW(out MSG msg, IntPtr hwnd, uint from, uint to, uint remove);
        [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint ms);
        [DllImport("winmm.dll")] static extern uint timeEndPeriod(uint ms);

        readonly List<string> lines = new List<string>();
        readonly Dictionary<uint, string> names = new Dictionary<uint, string>();
        readonly Thread thread;
        volatile bool stop;

        public Front()
        {
            thread = new Thread(Run) { IsBackground = true, Priority = ThreadPriority.AboveNormal };
            thread.Start();
        }

        /// <summary>A window by its class, its title and whose it is.</summary>
        public static string Say(IntPtr hwnd)
        {
            if (hwnd == IntPtr.Zero) return "nothing";
            var name = new StringBuilder(128);
            var title = new StringBuilder(128);
            uint process;
            GetClassNameW(hwnd, name, 128);
            GetWindowTextW(hwnd, title, 128);
            GetWindowThreadProcessId(hwnd, out process);
            string whose = "?";
            try { using (var of = Process.GetProcessById((int)process)) whose = of.ProcessName; } catch (Exception) { }
            // A page's own window lies in the one that shows it: that one is what counts.
            IntPtr root = GetAncestor(hwnd, 2); // GA_ROOT
            string within = root == hwnd || root == IntPtr.Zero ? "" : ", in " + Say(root);
            return "'" + title + "', class " + name + ", " + whose + " (" + process + ")" + within;
        }

        public static string Now() { return Say(GetForegroundWindow()); }

        void Add(string how, IntPtr hwnd)
        {
            string line = DateTime.UtcNow.ToString("HH:mm:ss.ffffff") + "Z " + how + " " + Say(hwnd);
            lock (lines) lines.Add(line);
        }

        void Run()
        {
            timeBeginPeriod(1);
            Told told = (hook, what, hwnd, thing, child, of, time) => Add("told:", hwnd);
            IntPtr hooked = SetWinEventHook(3, 3, IntPtr.Zero, told, 0, 0, 0); // EVENT_SYSTEM_FOREGROUND, out of context
            IntPtr before = new IntPtr(-1);
            while (!stop)
            {
                IntPtr now = GetForegroundWindow();
                if (now != before) { before = now; Add("seen:", now); }
                MSG msg;
                PeekMessageW(out msg, IntPtr.Zero, 0, 0, 1); // which is what calls `told`
                Thread.Sleep(1);
            }
            if (hooked != IntPtr.Zero) UnhookWinEvent(hooked);
            GC.KeepAlive(told);
            timeEndPeriod(1);
        }

        /// <summary>The changes since the last call, oldest first.</summary>
        public string[] Cut()
        {
            lock (lines)
            {
                var cut = lines.ToArray();
                lines.Clear();
                return cut;
            }
        }

        public void Dispose() { stop = true; thread.Join(); }
    }
}
