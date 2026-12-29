// The glitch watcher's eyes (glitches.ps1, docs/windows.md). A Recorder
// grabs one area of the screen once per composed frame (it waits on
// DwmFlush, so it sees what the compositor shows, at its rate) on a thread
// of its own while the script acts, and notes with each frame the cursor,
// the pointer, the window in front and where our windows are. The judges
// below then look for what the owner saw: a caption Windows drew over our
// windows (matched against one Windows draws for a window of the old shape,
// `PaintCaptions`), a resize cursor, panel content that is not the panel
// being opened, a panel that pops in or out in one frame, and an open tray
// tile with no glyph.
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
        [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT point);
        [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flags);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint exStyle, string className, string title, uint style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr instance, IntPtr param);
        [DllImport("user32.dll")] static extern bool DestroyWindow(IntPtr hwnd);
        [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hwnd, int cmd);
        [DllImport("user32.dll")] static extern int SetWindowRgn(IntPtr hwnd, IntPtr region, bool redraw);
        [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr hwnd, uint msg, IntPtr wparam, IntPtr lparam);
        [DllImport("user32.dll")] static extern bool RedrawWindow(IntPtr hwnd, IntPtr rect, IntPtr region, uint flags);
        [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr hwnd, out RECT rect);
        [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr hwnd, ref POINT point);
        [DllImport("gdi32.dll")] static extern IntPtr CreateRectRgn(int left, int top, int right, int bottom);
        [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr hwnd, int attribute, ref int value, int size);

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
            /// <summary>The top-level window under the pointer.</summary>
            public long Under;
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
                if (GetCursorPos(out p)) { shot.X = p.X; shot.Y = p.Y; shot.Under = GetAncestor(WindowFromPoint(p), 2).ToInt64(); }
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

            /// <summary>Stops grabbing first: the thread still copies from the grabber's picture.</summary>
            public void Dispose() { Finish(); grabber.Dispose(); }
        }

        /// <summary>
        /// What Windows draws for a window of the old shape (an overlapped
        /// tool window with a caption, a system menu and both boxes, its
        /// compositor frame off as a region turns it off): the strip above
        /// its client area, inactive and active, grabbed from a throwaway
        /// window of the given size and title on this screen. `Top` is the
        /// strip's height; `Lum` its luminance, row by row; `Pixels` its
        /// B, G, R, unused bytes.
        /// </summary>
        public sealed class Caption
        {
            public int Width, Top;
            public double[] Lum;
            public byte[] Pixels;
            public bool Active;
        }

        public static Caption[] PaintCaptions(int x, int y, int width, int height, string title)
        {
            // WS_CLIPSIBLINGS | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX,
            // and TOPMOST | TOOLWINDOW | WINDOWEDGE | NOACTIVATE: the dock's
            // styles before this round, as read back.
            IntPtr hwnd = CreateWindowExW(0x08000188, "Static", title, 0x04CB0000, x, y, width, height, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
            if (hwnd == IntPtr.Zero) return new Caption[0];
            try
            {
                int disabled = 1; // DWMNCRP_DISABLED
                DwmSetWindowAttribute(hwnd, 2, ref disabled, 4); // DWMWA_NCRENDERING_POLICY
                SetWindowRgn(hwnd, CreateRectRgn(0, 0, width, height), true);
                ShowWindow(hwnd, 4); // SW_SHOWNOACTIVATE
                RedrawWindow(hwnd, IntPtr.Zero, IntPtr.Zero, 0x0001 | 0x0400 | 0x0100); // INVALIDATE | FRAME | UPDATENOW
                var client = new POINT();
                ClientToScreen(hwnd, ref client);
                int top = Math.Max(1, Math.Min(height, client.Y - y));
                var captions = new List<Caption>();
                foreach (bool active in new[] { false, true })
                {
                    SendMessageW(hwnd, 0x0086, (IntPtr)(active ? 1 : 0), IntPtr.Zero); // WM_NCACTIVATE
                    DwmFlush(); DwmFlush(); Thread.Sleep(60); DwmFlush();
                    using (var grabber = new Frames.Grabber(x, y, width, top))
                    {
                        byte[] pixels = grabber.Grab();
                        captions.Add(new Caption { Width = width, Top = top, Pixels = pixels, Lum = Luminance(pixels, width, 0, 0, width, top), Active = active });
                    }
                }
                return captions.ToArray();
            }
            finally { DestroyWindow(hwnd); }
        }

        static double[] Luminance(byte[] f, int width, int left, int top, int w, int h)
        {
            var lum = new double[w * h];
            for (int y = 0; y < h; y++)
            {
                for (int x = 0; x < w; x++)
                {
                    int i = ((top + y) * width + left + x) * 4;
                    lum[y * w + x] = 0.114 * f[i] + 0.587 * f[i + 1] + 0.299 * f[i + 2];
                }
            }
            return lum;
        }

        /// <summary>
        /// How much a frame shows `c` on a window whose top-left corner is at
        /// (left, top) in the frame: the best normalised correlation, over
        /// shifts of up to 3 pixels, of the caption's close button (its last
        /// 2 x Top columns) and of its title (its first 6 x Top columns), on
        /// the strip's rows from `firstRow` (what the window's region lets
        /// show). Returns { close button, title }; about 1 where Windows drew
        /// the caption, about 0.5 at most on the dock's own pixels.
        /// </summary>
        public static double[] CaptionScore(byte[] f, int width, int height, int left, int top, int firstRow, Caption c)
        {
            int r0 = Math.Max(0, firstRow), rows = c.Top - r0;
            if (rows < 4) return new double[] { 0, 0 };
            int span = Math.Min(c.Width, 2 * c.Top);
            int titleSpan = Math.Min(c.Width, 6 * c.Top);
            return new[]
            {
                Best(f, width, height, left, top, c, c.Width - span, r0, span, rows),
                Best(f, width, height, left, top, c, 0, r0, titleSpan, rows),
            };
        }

        static double Best(byte[] f, int width, int height, int left, int top, Caption c, int cx, int cy, int w, int h)
        {
            var t = new double[w * h];
            for (int y = 0; y < h; y++) Array.Copy(c.Lum, (cy + y) * c.Width + cx, t, y * w, w);
            DoubleCenter(t, w, h);
            double best = 0;
            for (int dy = -3; dy <= 3; dy++)
            {
                for (int dx = -3; dx <= 3; dx++)
                {
                    int fx = left + cx + dx, fy = top + cy + dy;
                    if (fx < 0 || fy < 0 || fx + w > width || fy + h > height) continue;
                    var patch = Luminance(f, width, fx, fy, w, h);
                    DoubleCenter(patch, w, h);
                    best = Math.Max(best, Correlate(t, patch));
                }
            }
            return best;
        }

        // Takes each row's mean, then each column's, out of a patch: what is
        // left is shape (a caption's text, its close button's cross), not
        // bands (a glass rim, a window's edge) or a caption's gradient.
        static void DoubleCenter(double[] a, int w, int h)
        {
            for (int y = 0; y < h; y++)
            {
                double m = 0;
                for (int x = 0; x < w; x++) m += a[y * w + x];
                m /= w;
                for (int x = 0; x < w; x++) a[y * w + x] -= m;
            }
            for (int x = 0; x < w; x++)
            {
                double m = 0;
                for (int y = 0; y < h; y++) m += a[y * w + x];
                m /= h;
                for (int y = 0; y < h; y++) a[y * w + x] -= m;
            }
        }

        static double Correlate(double[] a, double[] b)
        {
            int n = a.Length;
            double ma = 0, mb = 0;
            for (int i = 0; i < n; i++) { ma += a[i]; mb += b[i]; }
            ma /= n; mb /= n;
            double ab = 0, aa = 0, bb = 0;
            for (int i = 0; i < n; i++)
            {
                double da = a[i] - ma, db = b[i] - mb;
                ab += da * db; aa += da * da; bb += db * db;
            }
            // A flat template or a flat frame (nothing drawn) is no match.
            return aa > 1e-6 && bb > n * 4.0 ? ab / Math.Sqrt(aa * bb) : 0;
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

        static double Saturation(int r, int g, int b)
        {
            int max = Math.Max(r, Math.Max(g, b)), min = Math.Min(r, Math.Min(g, b));
            return max == 0 ? 0 : (double)(max - min) / max;
        }

        /// <summary>
        /// The open tile's look (Figma Panel = Open): a 2 px accent ring just
        /// inside its edge, on page/raised, with the glyph in ink. Returns
        /// how many of the ring's three samples (left and right at mid
        /// height, top at mid width, 1 px in) are a chromatic colour that
        /// stands apart from the tile's fill, then the mean saturation of
        /// the glyph's pixels (ink is near 0, an accent glyph is not).
        /// </summary>
        public static double[] OpenLook(byte[] f, int width, int left, int top, int w, int h)
        {
            int x0 = left + w / 5, x1 = left + w - w / 5, y0 = top + h / 5, y1 = top + h - h / 5;
            var counts = new Dictionary<int, int>();
            for (int y = y0; y < y1; y++)
            {
                for (int x = x0; x < x1; x++)
                {
                    int i = (y * width + x) * 4;
                    int key = (f[i + 2] >> 4) << 8 | (f[i + 1] >> 4) << 4 | (f[i] >> 4);
                    int seen;
                    counts.TryGetValue(key, out seen);
                    counts[key] = seen + 1;
                }
            }
            int common = 0, most = -1;
            foreach (var pair in counts) { if (pair.Value > most) { most = pair.Value; common = pair.Key; } }
            int cr = ((common >> 8) & 15) * 16 + 8, cg = ((common >> 4) & 15) * 16 + 8, cb = (common & 15) * 16 + 8;
            // The ring sits inside the edge, 2 px at 100%. A box UI
            // Automation reports can be a pixel or two off the drawn edge
            // (fractional layout), so each of the three points walks 6 px
            // in from the edge and counts if the ring shows on any of them.
            int ring = 0;
            foreach (var at in new[] { new[] { left, top + h / 2, 1, 0 }, new[] { left + w - 1, top + h / 2, -1, 0 }, new[] { left + w / 2, top, 0, 1 } })
            {
                for (int step = 0; step < 6; step++)
                {
                    int x = at[0] + at[2] * step, y = at[1] + at[3] * step;
                    int i = (y * width + x) * 4;
                    int r = f[i + 2], g = f[i + 1], b = f[i];
                    if (Math.Abs(r - cr) + Math.Abs(g - cg) + Math.Abs(b - cb) > 60 && Saturation(r, g, b) > 0.2) { ring++; break; }
                }
            }
            double sat = 0;
            int ink = 0;
            for (int y = y0; y < y1; y++)
            {
                for (int x = x0; x < x1; x++)
                {
                    int i = (y * width + x) * 4;
                    int r = f[i + 2], g = f[i + 1], b = f[i];
                    if (Math.Abs(r - cr) + Math.Abs(g - cg) + Math.Abs(b - cb) > 90) { sat += Saturation(r, g, b); ink++; }
                }
            }
            return new[] { ring, ink > 0 ? sat / ink : 0 };
        }

        /// <summary>
        /// How far from one side of a frame (0 left, 1 top, 2 right, 3
        /// bottom) anything shows that `rest` doesn't, in pixels, looking no
        /// further than `depth`. 0 when that side looks as it does in `rest`.
        /// </summary>
        public static int Reach(byte[] f, byte[] rest, int width, int height, int side, int depth)
        {
            bool across = side == 0 || side == 2;
            int length = across ? height : width;
            for (int from = Math.Min(depth, across ? width : height) - 1; from >= 0; from--)
            {
                for (int along = 0; along < length; along++)
                {
                    int x = across ? (side == 0 ? from : width - 1 - from) : along;
                    int y = across ? along : (side == 1 ? from : height - 1 - from);
                    int at = (y * width + x) * 4;
                    for (int c = 0; c < 3; c++) if (Math.Abs(f[at + c] - rest[at + c]) > 6) return from + 1;
                }
            }
            return 0;
        }

        /// <summary>
        /// What is wrong in the frames of a dock going from one side of the
        /// strip to the other, as "frame index|what": it leaves the old side
        /// once and for good, then grows from the new one without falling
        /// back. Reaches in pixels, frame by frame; `slack` is what a frame
        /// may fall back without counting.
        /// </summary>
        public static List<string> EdgeChange(int[] old, int[] now, int slack)
        {
            var wrong = new List<string>();
            bool gone = false;
            int most = 0;
            for (int i = 0; i < old.Length; i++)
            {
                if (old[i] == 0) gone = true;
                else if (gone) wrong.Add(i + "|the dock shows on the old edge again, " + old[i] + " px of it");
                if (now[i] > 0 && old[i] > 0) wrong.Add(i + "|the dock shows on both edges, " + old[i] + " px on the old and " + now[i] + " px on the new");
                if (now[i] < most - slack) wrong.Add(i + "|the dock falls back on the new edge, from " + most + " px to " + now[i]);
                most = Math.Max(most, now[i]);
            }
            return wrong;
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
