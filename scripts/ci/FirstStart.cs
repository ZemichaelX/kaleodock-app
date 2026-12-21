// Watches the bottom of the screen frame by frame while the dock starts
// (first-start.ps1). Each grab is compared with one of the bare desktop
// there (taken with the taskbar out of the way): a grab that matches it
// shows nothing at all where the taskbar was, no taskbar and no dock. Each
// grab also notes whether the taskbar window is up and the dock window
// shown, for the timeline. Compiled with Frames.cs (its Grabber).
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;

namespace KaleoCi
{
    public static class FirstStart
    {
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string cls, string title);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out Rect rect);
        [DllImport("user32.dll")] static extern int GetSystemMetrics(int index);

        [StructLayout(LayoutKind.Sequential)]
        struct Rect { public int Left, Top, Right, Bottom; }

        /// <summary>One grab: when (ms since Start), how many pixels differ from the desktop, and the two windows.</summary>
        public struct Grab
        {
            public double At;
            public int Drawn;
            public bool TaskbarUp, DockShown;
        }

        public sealed class Result
        {
            public int Grabs, Bare;
            public double Milliseconds, FirstBareAt = -1, LongestBareMs, TaskbarDownAt = -1, DockShownAt = -1, DockDrawnAt = -1;
            /// <summary>The bare grab picked to save (the first), or null.</summary>
            public byte[] BareFrame;
            public List<Grab> Timeline = new List<Grab>();
        }

        // A pixel counts as drawn when a channel is this far from the bare
        // desktop's.
        const int Off = 10;
        // The bottom rows are left out: an auto-hidden taskbar keeps a sliver
        // there, which the bare desktop was grabbed with.
        public const int SkipRows = 4;

        // The taskbar window is up: shown, and more than its auto-hide sliver on screen.
        static bool TaskbarUp()
        {
            IntPtr tray = FindWindowW("Shell_TrayWnd", null);
            if (tray == IntPtr.Zero || !IsWindowVisible(tray)) return false;
            Rect r;
            if (!GetWindowRect(tray, out r)) return false;
            int h = GetSystemMetrics(1);
            return r.Top < h - 4 && r.Bottom > 4;
        }

        static bool DockShown()
        {
            IntPtr dock = FindWindowW(null, "Kaleo Dock");
            return dock != IntPtr.Zero && IsWindowVisible(dock);
        }

        /// <summary>Pixels of `frame` off the bare desktop, the bottom rows left out.</summary>
        public static int Drawn(byte[] frame, byte[] bare, int width, int height)
        {
            int count = 0, end = Math.Max(0, height - SkipRows) * width * 4;
            for (int i = 0; i + 3 < end; i += 4)
            {
                int d = Math.Max(Math.Abs(frame[i] - bare[i]), Math.Max(Math.Abs(frame[i + 1] - bare[i + 1]), Math.Abs(frame[i + 2] - bare[i + 2])));
                if (d > Off) count++;
            }
            return count;
        }

        public sealed class Watcher : IDisposable
        {
            readonly Frames.Grabber grabber;
            readonly byte[] bare;
            readonly int minDrawn;
            readonly Thread thread;
            readonly Result result = new Result();
            readonly Stopwatch clock = new Stopwatch();
            volatile bool stop;

            /// <summary>
            /// Grabs (x, y, width, height) as fast as it can until Stop. `bare`
            /// is a grab of the same area with nothing there but the
            /// desktop; a grab with fewer than `minDrawn` pixels off it is
            /// bare.
            /// </summary>
            public Watcher(int x, int y, int width, int height, byte[] bare, int minDrawn)
            {
                grabber = new Frames.Grabber(x, y, width, height);
                this.bare = bare;
                this.minDrawn = minDrawn;
                thread = new Thread(Run) { IsBackground = true, Priority = ThreadPriority.AboveNormal };
            }

            /// <summary>Milliseconds since Start, on the timeline's clock.</summary>
            public double Now { get { return clock.Elapsed.TotalMilliseconds; } }

            public void Start()
            {
                clock.Start();
                thread.Start();
            }

            void Run()
            {
                double bareSince = -1;
                while (!stop)
                {
                    double at = clock.Elapsed.TotalMilliseconds;
                    bool up = TaskbarUp(), shown = DockShown();
                    byte[] frame = grabber.Grab();
                    int drawn = Drawn(frame, bare, grabber.Width, grabber.Height);
                    var grab = new Grab { At = at, Drawn = drawn, TaskbarUp = up, DockShown = shown };
                    result.Timeline.Add(grab);
                    result.Grabs++;
                    if (!up && result.TaskbarDownAt < 0) result.TaskbarDownAt = at;
                    if (shown && result.DockShownAt < 0) result.DockShownAt = at;
                    if (drawn < minDrawn)
                    {
                        result.Bare++;
                        if (result.FirstBareAt < 0) { result.FirstBareAt = at; result.BareFrame = frame; }
                        if (bareSince < 0) bareSince = at;
                        result.LongestBareMs = Math.Max(result.LongestBareMs, at - bareSince);
                    }
                    else
                    {
                        // A bare run lasts until this grab.
                        if (bareSince >= 0) result.LongestBareMs = Math.Max(result.LongestBareMs, at - bareSince);
                        bareSince = -1;
                        // Drawn with the taskbar down: the dock is what shows.
                        if (!up && result.DockDrawnAt < 0) result.DockDrawnAt = at;
                    }
                    Thread.Sleep(1);
                }
                result.Milliseconds = clock.Elapsed.TotalMilliseconds;
            }

            public Result Stop()
            {
                stop = true;
                thread.Join();
                return result;
            }

            public void Dispose()
            {
                if (!stop) Stop();
                grabber.Dispose();
            }
        }
    }
}
