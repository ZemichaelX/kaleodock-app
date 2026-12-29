// Watches the bottom of the screen frame by frame while the dock starts
// (first-start.ps1). Each grab notes whether the taskbar window is up and
// the dock window shown. Once the dock has settled (the last grab), every
// grab taken with the taskbar down is scored: how much of the dock's
// picture it shows. The dock's picture is wherever the settled grab
// differs from the bare desktop (grabbed first, with the taskbar out of
// the way); a pixel of it counts as shown where the grab matches the
// settled one there. A grab with the taskbar down and less than half the
// dock shown is a gap: the taskbar is gone and the dock isn't there in
// its place (nothing, an empty window, or its backdrop alone). Compiled
// with Frames.cs (its Grabber).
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

        /// <summary>One grab: when (ms since Start), the two windows, and the share of the dock shown (-1 with the taskbar up).</summary>
        public struct Grab
        {
            public double At, Shown;
            public bool TaskbarUp, DockShown;
        }

        public sealed class Result
        {
            public int Grabs, DownGrabs, Gaps, DockPixels;
            public double Milliseconds, FirstGapAt = -1, LongestGapMs, TaskbarDownAt = -1, DockShownAt = -1, LeastShown = 1;
            /// <summary>The first gap's grab, and the settled grab, for the log; null if none.</summary>
            public byte[] GapFrame, Settled;
            public List<Grab> Timeline = new List<Grab>();
        }

        // A pixel differs when a channel is this far off.
        const int Off = 10;
        // A grab with the taskbar down and less of the dock shown than this is a gap.
        public const double MinShown = 0.5;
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

        static bool Near(byte[] a, byte[] b, int i)
        {
            return Math.Abs(a[i] - b[i]) <= Off && Math.Abs(a[i + 1] - b[i + 1]) <= Off && Math.Abs(a[i + 2] - b[i + 2]) <= Off;
        }

        /// <summary>Pixels of `frame` off `reference`, the bottom rows left out.</summary>
        public static int Drawn(byte[] frame, byte[] reference, int width, int height)
        {
            int count = 0, end = Math.Max(0, height - SkipRows) * width * 4;
            for (int i = 0; i + 3 < end; i += 4)
            {
                if (!Near(frame, reference, i)) count++;
            }
            return count;
        }

        /// <summary>The share of the dock's settled picture `frame` shows: of the pixels where `settled` is off the bare desktop, how many `frame` matches.</summary>
        public static double Shown(byte[] frame, byte[] settled, byte[] bare, int width, int height)
        {
            int dock = 0, shown = 0, end = Math.Max(0, height - SkipRows) * width * 4;
            for (int i = 0; i + 3 < end; i += 4)
            {
                if (Near(settled, bare, i))
                {
                    continue;
                }
                dock++;
                if (Near(frame, settled, i)) shown++;
            }
            return dock == 0 ? 0 : (double)shown / dock;
        }

        public sealed class Watcher : IDisposable
        {
            readonly Frames.Grabber grabber;
            readonly byte[] bare;
            readonly Thread thread;
            readonly Result result = new Result();
            readonly Stopwatch clock = new Stopwatch();
            // Grabs with the taskbar down, scored once the dock has settled.
            readonly List<KeyValuePair<int, byte[]>> down = new List<KeyValuePair<int, byte[]>>();
            volatile bool stop;

            /// <summary>
            /// Grabs (x, y, width, height) as fast as it can until Stop. `bare`
            /// is a grab of the same area with nothing there but the desktop.
            /// </summary>
            public Watcher(int x, int y, int width, int height, byte[] bare)
            {
                grabber = new Frames.Grabber(x, y, width, height);
                this.bare = bare;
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
                while (!stop)
                {
                    double at = clock.Elapsed.TotalMilliseconds;
                    bool up = TaskbarUp(), shown = DockShown();
                    byte[] frame = grabber.Grab();
                    result.Timeline.Add(new Grab { At = at, Shown = -1, TaskbarUp = up, DockShown = shown });
                    result.Grabs++;
                    if (!up)
                    {
                        if (result.TaskbarDownAt < 0) result.TaskbarDownAt = at;
                        down.Add(new KeyValuePair<int, byte[]>(result.Timeline.Count - 1, frame));
                    }
                    if (shown && result.DockShownAt < 0) result.DockShownAt = at;
                    Thread.Sleep(1);
                }
                result.Milliseconds = clock.Elapsed.TotalMilliseconds;
            }

            /// <summary>Stops grabbing and scores the grabs with the taskbar down against the last one, the dock settled.</summary>
            public Result Stop()
            {
                stop = true;
                thread.Join();
                if (down.Count == 0) return result;
                byte[] settled = down[down.Count - 1].Value;
                result.Settled = settled;
                int width = grabber.Width, end = Math.Max(0, grabber.Height - SkipRows) * width * 4;
                var dock = new List<int>();
                for (int i = 0; i + 3 < end; i += 4)
                {
                    if (!Near(settled, bare, i)) dock.Add(i);
                }
                result.DockPixels = dock.Count;
                double gapSince = -1;
                foreach (var pair in down)
                {
                    int shown = 0;
                    foreach (int i in dock)
                    {
                        if (Near(pair.Value, settled, i)) shown++;
                    }
                    double share = dock.Count == 0 ? 0 : (double)shown / dock.Count;
                    Grab grab = result.Timeline[pair.Key];
                    grab.Shown = share;
                    result.Timeline[pair.Key] = grab;
                    result.DownGrabs++;
                    result.LeastShown = Math.Min(result.LeastShown, share);
                    if (share < MinShown)
                    {
                        result.Gaps++;
                        if (result.FirstGapAt < 0) { result.FirstGapAt = grab.At; result.GapFrame = pair.Value; }
                        if (gapSince < 0) gapSince = grab.At;
                        result.LongestGapMs = Math.Max(result.LongestGapMs, grab.At - gapSince);
                    }
                    else
                    {
                        // A gap lasts until this grab.
                        if (gapSince >= 0) result.LongestGapMs = Math.Max(result.LongestGapMs, grab.At - gapSince);
                        gapSince = -1;
                    }
                }
                down.Clear();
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
