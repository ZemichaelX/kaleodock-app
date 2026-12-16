// The glitch watcher's eyes (glitches.ps1, docs/windows.md). A Recorder
// grabs one area of the screen once per composed frame (it waits on
// DwmFlush, so it sees what the compositor shows, at its rate) on a thread
// of its own while the script acts, and notes with each frame the cursor,
// the pointer, the window in front and where our windows are. The judges
// below then look for what the owner saw: a caption or frame drawn by
// Windows over our windows, a resize cursor, panel content that is not the
// panel being opened, a panel that pops in or out in one frame, and an
// open tray tile with no glyph.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;

namespace KaleoCi
{
    public static class Watch
    {
        [DllImport("dwmapi.dll")] static extern int DwmFlush();
        [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT point);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
        [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr hwnd, out RECT box);
        [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();

        [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
        [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }

        /// <summary>One composed frame and what was true when it was grabbed.</summary>
        public sealed class Shot
        {
            public double At;
            public byte[] Pixels;
            public string Cursor;
            public int X, Y;
            public long Front;
            /// <summary>Per watched window: its rect on screen, whether it is visible, its region's box (window coordinates) and the region's kind (0 error, 1 null, 2 simple, 3 complex; 0 when it has none).</summary>
            public RECT[] Rects;
            public bool[] Shown;
            public RECT[] Regions;
            public int[] RegionKinds;
        }

        public sealed class Recorder : IDisposable
        {
            readonly Frames.Grabber grabber;
            readonly IntPtr[] windows;
            readonly int max;
            readonly Stopwatch clock = new Stopwatch();
            Thread thread;
            volatile bool stop;
            public readonly List<Shot> Shots = new List<Shot>();
            public int X { get { return grabber.X; } }
            public int Y { get { return grabber.Y; } }
            public int Width { get { return grabber.Width; } }
            public int Height { get { return grabber.Height; } }

            public Recorder(int x, int y, int width, int height, IntPtr[] watched, int maxFrames)
            {
                grabber = new Frames.Grabber(x, y, width, height);
                windows = watched;
                max = maxFrames;
            }

            /// <summary>Grabs one frame now, on the caller's thread.</summary>
            public Shot Take()
            {
                var shot = new Shot { At = clock.Elapsed.TotalMilliseconds, Pixels = grabber.Grab(), Cursor = Probe.Cursor(), Front = GetForegroundWindow().ToInt64() };
                POINT p;
                if (GetCursorPos(out p)) { shot.X = p.X; shot.Y = p.Y; }
                int n = windows.Length;
                shot.Rects = new RECT[n]; shot.Shown = new bool[n]; shot.Regions = new RECT[n]; shot.RegionKinds = new int[n];
                for (int i = 0; i < n; i++)
                {
                    GetWindowRect(windows[i], out shot.Rects[i]);
                    shot.Shown[i] = IsWindowVisible(windows[i]);
                    shot.RegionKinds[i] = GetWindowRgnBox(windows[i], out shot.Regions[i]);
                }
                return shot;
            }

            public void Start()
            {
                clock.Start();
                thread = new Thread(Run) { IsBackground = true, Priority = ThreadPriority.AboveNormal };
                thread.Start();
            }

            void Run()
            {
                while (!stop)
                {
                    DwmFlush();
                    var shot = Take();
                    lock (Shots)
                    {
                        if (Shots.Count < max) Shots.Add(shot);
                    }
                }
            }

            /// <summary>Stops grabbing; returns the frames in order.</summary>
            public List<Shot> Finish()
            {
                stop = true;
                if (thread != null) thread.Join();
                return Shots;
            }

            public double Rate()
            {
                if (Shots.Count < 2) return 0;
                double span = Shots[Shots.Count - 1].At - Shots[0].At;
                return span > 0 ? (Shots.Count - 1) * 1000.0 / span : 0;
            }

            public void Dispose() { grabber.Dispose(); }
        }

        static int Step(byte[] f, int width, int a, int b)
        {
            int i = a * 4, j = b * 4;
            return Math.Abs(f[i] - f[j]) + Math.Abs(f[i + 1] - f[j + 1]) + Math.Abs(f[i + 2] - f[j + 2]);
        }

        /// <summary>
        /// Rows within `depth` of a window's top (frame coordinates for the
        /// window: left, top, right) where the colour steps from the row
        /// above along most of the window's width and at both of its ends:
        /// the top line of a frame or a caption Windows drew over the
        /// window. Returned as offsets from the window's top. The window's
        /// own full-width edges (its glass) show here too; the caller drops
        /// those seen at rest.
        /// </summary>
        public static List<int> EdgeRows(byte[] f, int width, int height, int left, int top, int right, int depth, int tolerance)
        {
            var rows = new List<int>();
            int span = right - left;
            if (span <= 0) return rows;
            int end = Math.Max(4, span / 12);
            for (int k = 0; k < depth; k++)
            {
                int y = top + k;
                if (y < 1 || y >= height) continue;
                int hits = 0, atLeft = 0, atRight = 0;
                for (int x = Math.Max(0, left); x < Math.Min(width, right); x++)
                {
                    if (Step(f, width, y * width + x, (y - 1) * width + x) > tolerance)
                    {
                        hits++;
                        if (x < left + end) atLeft++;
                        if (x >= right - end) atRight++;
                    }
                }
                if (hits > span * 6 / 10 && atLeft > end / 2 && atRight > end / 2) rows.Add(k);
            }
            return rows;
        }

        /// <summary>
        /// Columns within `depth` of a window's left or right side where the
        /// colour steps from the column beside along most of the rows from
        /// `top` to `bottom`: the side of a frame. Offsets from the left side
        /// are positive, from the right side negative (-1 is the last column).
        /// </summary>
        public static List<int> EdgeColumns(byte[] f, int width, int height, int left, int right, int top, int bottom, int depth, int tolerance)
        {
            var columns = new List<int>();
            int rows = bottom - top;
            if (rows <= 4) return columns;
            for (int k = 0; k < depth; k++)
            {
                foreach (int side in new[] { 1, -1 })
                {
                    int x = side > 0 ? left + k : right - 1 - k;
                    int beside = side > 0 ? x - 1 : x + 1;
                    if (x < 0 || x >= width || beside < 0 || beside >= width) continue;
                    int hits = 0;
                    for (int y = Math.Max(0, top); y < Math.Min(height, bottom); y++)
                    {
                        if (Step(f, width, y * width + x, y * width + beside) > tolerance) hits++;
                    }
                    if (hits > rows * 7 / 10) columns.Add(side > 0 ? k : -1 - k);
                }
            }
            return columns;
        }

        /// <summary>Strongly red pixels in a rectangle: the close button Windows' basic caption draws.</summary>
        public static int Red(byte[] f, int width, int left, int top, int right, int bottom)
        {
            int count = 0;
            for (int y = Math.Max(0, top); y < bottom; y++)
            {
                for (int x = Math.Max(0, left); x < Math.Min(width, right); x++)
                {
                    int i = (y * width + x) * 4;
                    if (i + 2 >= f.Length) return count;
                    int r = f[i + 2], g = f[i + 1], b = f[i];
                    if (r > 180 && g < 100 && b < 100 && r - Math.Max(g, b) > 110) count++;
                }
            }
            return count;
        }

        /// <summary>A rectangle of a frame, averaged in blocks of `block` pixels: three numbers (B, G, R) a block.</summary>
        public static double[] Blocks(byte[] f, int width, int left, int top, int w, int h, int block)
        {
            int bw = w / block, bh = h / block;
            var means = new double[bw * bh * 3];
            for (int by = 0; by < bh; by++)
            {
                for (int bx = 0; bx < bw; bx++)
                {
                    long s0 = 0, s1 = 0, s2 = 0;
                    for (int y = 0; y < block; y++)
                    {
                        int row = (top + by * block + y) * width + left + bx * block;
                        for (int x = 0; x < block; x++)
                        {
                            int i = (row + x) * 4;
                            s0 += f[i]; s1 += f[i + 1]; s2 += f[i + 2];
                        }
                    }
                    int at = (by * bw + bx) * 3;
                    double n = block * block;
                    means[at] = s0 / n; means[at + 1] = s1 / n; means[at + 2] = s2 / n;
                }
            }
            return means;
        }

        /// <summary>
        /// Explains `frame` as the empty screen plus some of each expected
        /// look (`looks`: the panel settled, for each panel this act may
        /// show): frame = empty + sum(c_k * (look_k - empty)), by least
        /// squares. Returns the c_k, then the root mean square of what is
        /// left over as a share of the biggest look's own difference from
        /// empty. A fade or a short move leaves little over; other content
        /// (a previous panel, a different size) leaves a lot.
        /// </summary>
        public static double[] Explain(double[] frame, double[] empty, double[][] looks)
        {
            int k = looks.Length, n = frame.Length;
            var d = new double[k][];
            for (int a = 0; a < k; a++)
            {
                d[a] = new double[n];
                for (int i = 0; i < n; i++) d[a][i] = looks[a][i] - empty[i];
            }
            var y = new double[n];
            for (int i = 0; i < n; i++) y[i] = frame[i] - empty[i];
            var c = new double[k];
            if (k == 1)
            {
                double num = 0, den = 0;
                for (int i = 0; i < n; i++) { num += y[i] * d[0][i]; den += d[0][i] * d[0][i]; }
                c[0] = den > 0 ? num / den : 0;
            }
            else if (k == 2)
            {
                double a11 = 0, a12 = 0, a22 = 0, b1 = 0, b2 = 0;
                for (int i = 0; i < n; i++)
                {
                    a11 += d[0][i] * d[0][i]; a12 += d[0][i] * d[1][i]; a22 += d[1][i] * d[1][i];
                    b1 += y[i] * d[0][i]; b2 += y[i] * d[1][i];
                }
                double det = a11 * a22 - a12 * a12;
                if (Math.Abs(det) > 1e-9)
                {
                    c[0] = (b1 * a22 - b2 * a12) / det;
                    c[1] = (a11 * b2 - a12 * b1) / det;
                }
            }
            double left = 0, biggest = 0;
            for (int a = 0; a < k; a++)
            {
                double s = 0;
                for (int i = 0; i < n; i++) s += d[a][i] * d[a][i];
                biggest = Math.Max(biggest, s);
            }
            for (int i = 0; i < n; i++)
            {
                double r = y[i];
                for (int a = 0; a < k; a++) r -= c[a] * d[a][i];
                left += r * r;
            }
            var result = new double[k + 1];
            Array.Copy(c, result, k);
            result[k] = biggest > 0 ? Math.Sqrt(left / biggest) : 0;
            return result;
        }

        /// <summary>
        /// Share of the pixels in the middle of a rectangle (its inner 60%)
        /// that stand out from the rectangle's most common colour: a tile's
        /// glyph. A plain disc with no glyph scores about 0.
        /// </summary>
        public static double Ink(byte[] f, int width, int left, int top, int w, int h)
        {
            int x0 = left + w / 5, x1 = left + w - w / 5, y0 = top + h / 5, y1 = top + h - h / 5;
            var counts = new Dictionary<int, int>();
            int total = 0;
            for (int y = y0; y < y1; y++)
            {
                for (int x = x0; x < x1; x++)
                {
                    int i = (y * width + x) * 4;
                    int key = (f[i + 2] >> 4) << 8 | (f[i + 1] >> 4) << 4 | (f[i] >> 4);
                    int seen;
                    counts.TryGetValue(key, out seen);
                    counts[key] = seen + 1;
                    total++;
                }
            }
            if (total == 0) return 0;
            int common = 0, most = -1;
            foreach (var pair in counts) { if (pair.Value > most) { most = pair.Value; common = pair.Key; } }
            int cr = ((common >> 8) & 15) * 16 + 8, cg = ((common >> 4) & 15) * 16 + 8, cb = (common & 15) * 16 + 8;
            int ink = 0;
            for (int y = y0; y < y1; y++)
            {
                for (int x = x0; x < x1; x++)
                {
                    int i = (y * width + x) * 4;
                    if (Math.Abs(f[i + 2] - cr) + Math.Abs(f[i + 1] - cg) + Math.Abs(f[i] - cb) > 90) ink++;
                }
            }
            return (double)ink / total;
        }

        /// <summary>A rectangle of a frame as its own frame (for a PNG in the log).</summary>
        public static byte[] Crop(byte[] f, int width, int left, int top, int w, int h)
        {
            var copy = new byte[w * h * 4];
            for (int y = 0; y < h; y++) Buffer.BlockCopy(f, ((top + y) * width + left) * 4, copy, y * w * 4, w * 4);
            return copy;
        }
    }
}
