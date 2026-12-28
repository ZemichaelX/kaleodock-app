// The camera of edit-dock.ps1: a frame of the band the dock and Edit dock's
// panel use, up to 20 a second, with where both windows were, on a thread of
// its own while the script acts. What the windows did is kept of every
// frame, its picture (at half size) only when it differs from the last one
// kept: most of the time nothing moves, and the film is long.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;

namespace KaleoCi
{
    public static class Film
    {
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string name, string title);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
        [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr hwnd, out RECT box);

        [StructLayout(LayoutKind.Sequential)] struct RECT { public int Left, Top, Right, Bottom; }

        /// <summary>Where a window is on screen, or empty when it can't be seen: a popup is clipped to one pixel while it is being laid out, a hidden dock to a strip.</summary>
        public struct Place
        {
            public int Left, Top, Right, Bottom;
            public bool Seen { get { return Right - Left > 4 && Bottom - Top > 4; } }
            public bool Same(Place other) { return Left == other.Left && Top == other.Top && Right == other.Right && Bottom == other.Bottom; }
            public override string ToString() { return Seen ? Left + "," + Top + "-" + Right + "," + Bottom : "not seen"; }
        }

        public static Place Of(string title)
        {
            var place = new Place();
            IntPtr hwnd = FindWindowW(null, title);
            RECT at, clip;
            if (hwnd == IntPtr.Zero || !IsWindowVisible(hwnd) || !GetWindowRect(hwnd, out at)) return place;
            place.Left = at.Left; place.Top = at.Top; place.Right = at.Right; place.Bottom = at.Bottom;
            if (GetWindowRgnBox(hwnd, out clip) > 0)
            {
                place.Left = at.Left + clip.Left; place.Top = at.Top + clip.Top;
                place.Right = at.Left + clip.Right; place.Bottom = at.Top + clip.Bottom;
            }
            return place;
        }

        public sealed class Shot
        {
            public double At;
            public Place Panel, Dock;
            /// <summary>One colour all over: Windows gave no picture.</summary>
            public bool Blank;
            /// <summary>At half size, top row first, 4 bytes a pixel; null when it is the one before.</summary>
            public byte[] Pixels;
            /// <summary>The same at full size, when the camera was asked to keep it.</summary>
            public byte[] Whole;
        }

        public sealed class Camera : IDisposable
        {
            readonly Frames.Grabber grabber;
            readonly string panel, dock;
            readonly Stopwatch clock = Stopwatch.StartNew();
            readonly List<Shot> shots = new List<Shot>();
            readonly Thread thread;
            readonly bool keepsWhole;
            readonly int every;
            volatile bool stop;
            byte[] last;
            public int Width { get { return grabber.Width / 2; } }
            public int Height { get { return grabber.Height / 2; } }

            public Camera(int x, int y, int width, int height, string panelTitle, string dockTitle) : this(x, y, width, height, panelTitle, dockTitle, false) { }

            // whole: keeps each new picture at full size too, for small letters.
            public Camera(int x, int y, int width, int height, string panelTitle, string dockTitle, bool whole) : this(x, y, width, height, panelTitle, dockTitle, whole, 50) { }

            // every: ms from one frame to the next, as far as the machine can.
            public Camera(int x, int y, int width, int height, string panelTitle, string dockTitle, bool whole, int every)
            {
                keepsWhole = whole;
                this.every = every;
                grabber = new Frames.Grabber(x, y, width, height);
                panel = panelTitle; dock = dockTitle;
                thread = new Thread(Run) { IsBackground = true, Priority = ThreadPriority.AboveNormal };
                thread.Start();
            }

            void Run()
            {
                while (!stop)
                {
                    double from = clock.Elapsed.TotalMilliseconds;
                    var shot = new Shot { At = from, Panel = Of(panel), Dock = Of(dock) };
                    byte[] full = grabber.Grab();
                    byte[] half = Half(full, grabber.Width, grabber.Height);
                    shot.Blank = OneColour(half);
                    if (last == null || Differs(last, half)) { shot.Pixels = half; last = half; if (keepsWhole) shot.Whole = full; }
                    lock (shots) shots.Add(shot);
                    double left = every - (clock.Elapsed.TotalMilliseconds - from);
                    if (left > 1) Thread.Sleep((int)left);
                }
            }

            /// <summary>The frames since the last call, oldest first.</summary>
            public Shot[] Cut()
            {
                lock (shots)
                {
                    var cut = shots.ToArray();
                    shots.Clear();
                    return cut;
                }
            }

            public void Dispose() { stop = true; thread.Join(); grabber.Dispose(); }
        }

        public static byte[] Half(byte[] full, int width, int height)
        {
            int w = width / 2, h = height / 2;
            var half = new byte[w * h * 4];
            for (int y = 0; y < h; y++)
                for (int x = 0; x < w; x++)
                {
                    int from = (y * 2 * width + x * 2) * 4, to = (y * w + x) * 4;
                    for (int c = 0; c < 3; c++)
                        half[to + c] = (byte)((full[from + c] + full[from + 4 + c] + full[from + width * 4 + c] + full[from + width * 4 + 4 + c]) / 4);
                }
            return half;
        }

        public static bool OneColour(byte[] frame)
        {
            for (int i = 4; i < frame.Length; i += 4)
                if (frame[i] != frame[0] || frame[i + 1] != frame[1] || frame[i + 2] != frame[2]) return false;
            return true;
        }

        /// <summary>Whether more than a caret's worth of pixels changed.</summary>
        public static bool Differs(byte[] one, byte[] other)
        {
            int changed = 0;
            for (int i = 0; i < one.Length; i += 4)
                if (Math.Abs(one[i] - other[i]) > 8 || Math.Abs(one[i + 1] - other[i + 1]) > 8 || Math.Abs(one[i + 2] - other[i + 2]) > 8)
                    if (++changed > 20) return true;
            return false;
        }

        /// <summary>The longest time between two frames, in ms: what happened in it wasn't seen.</summary>
        public static double LongestGap(Shot[] shots)
        {
            double longest = 0;
            for (int i = 1; i < shots.Length; i++) longest = Math.Max(longest, shots[i].At - shots[i - 1].At);
            return longest;
        }

        /// <summary>Every place the panel had, in order: one when it opened once and never jumped.</summary>
        public static string[] Places(Shot[] shots)
        {
            var places = new List<string>();
            Place before = new Place();
            foreach (var shot in shots)
            {
                if (places.Count == 0 || !shot.Panel.Same(before)) places.Add(shot.Panel.ToString());
                before = shot.Panel;
            }
            return places.ToArray();
        }
    }
}
