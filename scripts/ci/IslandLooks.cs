// Follows the closed Island through a whole run (design.ps1): each time the
// app's log says it picked a look, what lies behind it is written down, and
// for a look that helps its letters (KD-443, help=1 and more) a picture is
// taken as soon as it rests, and its letters are read in it (Letters.cs).
// What the log counts, "worst", is the glass alone and can't judge those.
//
// It only reads: the log, the windows' order and the screen, on a thread of
// its own, ten times a second.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace KaleoCi {
    public sealed class IslandLook {
        // The app's own line, which names it.
        public string Line;
        public string Tone;
        public int Percent, Help, Scale;
        public double Worst;
        public string Behind = "not known";
        // The letters' contrast at its worst spot in the picture, and how
        // much stands out behind them; 0 with no reading, and then why
        // there is none.
        public double Letters, Clutter;
        public string Why = "the run ended first";
        public byte[] Picture;
        public int Width, Height;
    }

    public static class IslandLooks {
        [StructLayout(LayoutKind.Sequential)] struct Box { public int Left, Top, Right, Bottom; }
        [StructLayout(LayoutKind.Sequential)] struct Header {
            public uint Size; public int Width, Height; public ushort Planes, BitCount;
            public uint Compression, SizeImage; public int XPerMeter, YPerMeter; public uint ColoursUsed, ColoursImportant;
        }
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string cls, string title);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
        [DllImport("user32.dll")] static extern bool IsIconic(IntPtr hwnd);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out Box box);
        [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr hwnd, uint which);
        [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr hwnd, int index);
        [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr hwnd);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint process);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool SystemParametersInfoW(uint action, uint size, StringBuilder value, uint flags);
        [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int what, out int value, int size);
        [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr hwnd);
        [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr hwnd, IntPtr dc);
        [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
        [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc, IntPtr obj);
        [DllImport("gdi32.dll")] static extern bool BitBlt(IntPtr dest, int x, int y, int w, int h, IntPtr src, int sx, int sy, uint rop);
        [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr obj);
        [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
        [DllImport("gdi32.dll")] static extern bool GdiFlush();
        [DllImport("gdi32.dll")] static extern IntPtr CreateDIBSection(IntPtr dc, ref Header header, uint usage, out IntPtr bits, IntPtr section, uint offset);

        static IntPtr Island() { return FindWindowW(null, "Kaleo Dock Island"); }

        // What Windows says; a test of this file puts its own in their place.
        public static Func<bool> Shown = () => { var island = Island(); return island != IntPtr.Zero && IsWindowVisible(island); };
        public static Func<int> ScaleOf = () => { var island = Island(); return island == IntPtr.Zero ? 0 : (int)Math.Round(GetDpiForWindow(island) / 0.96); };
        public static Func<int, int, string> BehindAt = Under;
        public static Func<int, int, int, int, byte[]> Grab = GrabScreen;

        // The first window under the Island at a point of the screen, in
        // words: never its title. Kaleo's own are passed over.
        static string Under(int x, int y) {
            var island = Island();
            if (island == IntPtr.Zero) return "not known";
            uint own, process;
            GetWindowThreadProcessId(island, out own);
            for (var at = GetWindow(island, 2); at != IntPtr.Zero; at = GetWindow(at, 2)) {
                Box box; int cloaked;
                if (!IsWindowVisible(at) || IsIconic(at) || !GetWindowRect(at, out box)) continue;
                if (x < box.Left || x >= box.Right || y < box.Top || y >= box.Bottom) continue;
                if (DwmGetWindowAttribute(at, 14, out cloaked, 4) == 0 && cloaked != 0) continue;
                GetWindowThreadProcessId(at, out process);
                if (process == own) continue;
                var name = new StringBuilder(64);
                GetClassNameW(at, name, name.Capacity);
                if (name.ToString() == "Progman" || name.ToString() == "WorkerW") break;
                // As Windows gives its taskbar buttons: none for a tool
                // window, nor for one with an owner that doesn't ask for it.
                int style = GetWindowLongW(at, -20);
                bool asks = (style & 0x40000) != 0;
                bool button = asks || ((style & 0x80) == 0 && GetWindow(at, 4) == IntPtr.Zero);
                return button ? "a window" : "a window without a taskbar button";
            }
            var wallpaper = new StringBuilder(520);
            SystemParametersInfoW(0x73, (uint)wallpaper.Capacity, wallpaper, 0);
            return "the desktop, " + Path.GetFileNameWithoutExtension(wallpaper.ToString().Replace('\\', '/'));
        }

        static byte[] GrabScreen(int x, int y, int w, int h) {
            IntPtr bits, screen = GetDC(IntPtr.Zero), memory = CreateCompatibleDC(screen);
            var header = new Header { Size = 40, Width = w, Height = -h, Planes = 1, BitCount = 32 };
            IntPtr bitmap = CreateDIBSection(screen, ref header, 0, out bits, IntPtr.Zero, 0), previous = SelectObject(memory, bitmap);
            try {
                if (!BitBlt(memory, 0, 0, w, h, screen, x, y, 0x00CC0020)) return null;
                GdiFlush();
                var copy = new byte[w * h * 4];
                Marshal.Copy(bits, copy, 0, copy.Length);
                return copy;
            } finally {
                SelectObject(memory, previous); DeleteObject(bitmap); DeleteDC(memory); ReleaseDC(IntPtr.Zero, screen);
            }
        }

        // The closed Island in a picture of it: 44 high at 100%, its icon in
        // the first 44, then one line of words at mid-height or two. Each
        // half is read alone, so the smaller line can't hide behind the
        // larger one. As Letters.Read; 0 where one of them shows no letters.
        public static double[] ReadPill(byte[] bgra, int width, int left, int top, int right, int bottom, double scale, bool lightInk) {
            int from = left + (int)(44 * scale), to = right - (int)(12 * scale), mid = top + (int)(24 * scale);
            double worst = double.MaxValue, clutter = 0;
            foreach (var rows in new[] { new[] { top + (int)(6 * scale), mid }, new[] { mid, bottom - (int)(5 * scale) } }) {
                int w = to - from, h = rows[1] - rows[0];
                if (w < h) return new double[] { 0, 0 };
                var part = new byte[w * h * 4];
                for (int y = 0; y < h; y++) Buffer.BlockCopy(bgra, ((rows[0] + y) * width + from) * 4, part, y * w * 4, w * 4);
                var read = Letters.Read(part, w, h, w * 4, lightInk);
                if (read[0] == 0) return read;
                worst = Math.Min(worst, read[0]); clutter = Math.Max(clutter, read[1]);
            }
            return new[] { worst, clutter };
        }

        static readonly object Gate = new object();
        static readonly List<IslandLook> Seen = new List<IslandLook>();
        static List<IslandLook> waiting = new List<IslandLook>();
        static readonly List<int[]> Spans = new List<int[]>();
        static int top, bottom;
        static bool resting;
        // When what is on the screen last changed, and when it was picked.
        static DateTime changed, picked;
        static Thread thread;
        static volatile bool stop;
        static string failed;

        // Long enough for the Island to have come, and its look with it.
        const int RestMs = 900, GiveUpMs = 8000;

        static readonly Regex Pick = new Regex("popup tone: picked what=\"island\" tone=(\\w+) guard=\\w+ worst=([\\d.]+) percent=(\\d+) help=(\\d+)");
        static readonly Regex Surface = new Regex(@"island: surface spans=\[(.*)\] top=(-?\d+) bottom=(-?\d+)");

        static void GiveUp(string why) {
            foreach (var look in waiting) look.Why = why;
            waiting = new List<IslandLook>();
        }

        static void Heard(string line, DateTime now) {
            var pick = Pick.Match(line);
            if (pick.Success) {
                var look = new IslandLook {
                    Line = line.Trim(), Tone = pick.Groups[1].Value,
                    Worst = double.Parse(pick.Groups[2].Value, CultureInfo.InvariantCulture),
                    Percent = int.Parse(pick.Groups[3].Value), Help = int.Parse(pick.Groups[4].Value), Scale = ScaleOf(),
                };
                if (Spans.Count > 0) look.Behind = Behind();
                Seen.Add(look);
                if (waiting.Count > 0 && !Same(waiting[0], look)) GiveUp("another look came " + Ms(now - picked) + " after it");
                if (look.Help == 0) { GiveUp("another look came " + Ms(now - picked) + " after it"); return; }
                if (waiting.Count == 0) { picked = now; changed = now; }
                waiting.Add(look);
                return;
            }
            var surface = Surface.Match(line);
            if (surface.Success) {
                Spans.Clear();
                foreach (Match span in Regex.Matches(surface.Groups[1].Value, @"\((-?\d+), (-?\d+)\)"))
                    Spans.Add(new[] { int.Parse(span.Groups[1].Value), int.Parse(span.Groups[2].Value) });
                top = int.Parse(surface.Groups[2].Value); bottom = int.Parse(surface.Groups[3].Value);
                resting = true; changed = now;
            }
            else if (line.Contains("island: surface at rest")) { resting = true; changed = now; }
            else if (line.Contains("island: surface on its way")) resting = false;
            else if (line.Contains("island: shown")) changed = now;
            else if (line.Contains("island: hidden")) GiveUp("it was hidden " + Ms(now - picked) + " after it");
        }

        static string Ms(TimeSpan time) { return ((int)time.TotalMilliseconds).ToString() + " ms"; }
        static string Behind() { return BehindAt((Spans[0][0] + Spans[Spans.Count - 1][1]) / 2, (top + bottom) / 2); }
        static bool Same(IslandLook a, IslandLook b) {
            return a.Tone == b.Tone && a.Percent == b.Percent && a.Help == b.Help && a.Worst == b.Worst && a.Scale == b.Scale
                && (a.Behind == b.Behind || a.Behind == "not known" || b.Behind == "not known");
        }

        static void Look(DateTime now) {
            if (waiting.Count == 0) return;
            bool late = (now - picked).TotalMilliseconds > GiveUpMs;
            if (!Shown()) { if (late) GiveUp("it was not on the screen for 8 s"); return; }
            if (!resting || Spans.Count == 0) { if (late) GiveUp("it did not come to rest in 8 s"); return; }
            if ((now - changed).TotalMilliseconds < RestMs) return;
            var first = waiting[0];
            double scale = first.Scale / 100.0;
            if (Math.Abs(bottom - top - 44 * scale) > 3) { if (late) GiveUp("it was open, " + (bottom - top) + " px high"); return; }
            string behind = Behind();
            foreach (var look in waiting) if (look.Behind == "not known") look.Behind = behind;
            if (first.Behind != behind) { GiveUp("what lies behind it changed"); return; }
            var read = Take(first.Tone, scale);
            foreach (var look in waiting) {
                look.Letters = read.Letters; look.Clutter = read.Clutter; look.Why = read.Why;
                look.Picture = read.Picture; look.Width = read.Width; look.Height = read.Height;
            }
            waiting = new List<IslandLook>();
        }

        // A picture of the Island where the log says it rests, 12 px round
        // it, and what its letters read there.
        static IslandLook Take(string tone, double scale) {
            int left = Spans[0][0] - 12, up = Math.Max(0, top - 12), w = Spans[Spans.Count - 1][1] + 12 - left, h = bottom + 12 - up;
            var taken = new IslandLook { Tone = tone, Picture = Grab(left, up, w, h), Width = w, Height = h, Why = "no picture could be taken" };
            if (taken.Picture == null) return taken;
            double worst = double.MaxValue, clutter = 0;
            foreach (var span in Spans) {
                var read = ReadPill(taken.Picture, w, span[0] - left, top - up, span[1] - left, bottom - up, scale, tone == "Dark");
                worst = Math.Min(worst, read[0]); clutter = Math.Max(clutter, read[1]);
            }
            taken.Letters = worst; taken.Clutter = clutter;
            taken.Why = worst > 0 ? "" : "no letters were found in its picture";
            return taken;
        }

        // The closed Island as it is on the screen now, for a test that has
        // it there at rest; Why says it where it can't be read.
        public static IslandLook Now() {
            lock (Gate) {
                if (Seen.Count == 0 || Spans.Count == 0) return new IslandLook { Why = "the log has no look or no surface of it" };
                int scale = ScaleOf();
                if (!Shown() || !resting) return new IslandLook { Why = "it is not on the screen at rest" };
                if (Math.Abs(bottom - top - 0.44 * scale) > 3) return new IslandLook { Why = "it is not closed, " + (bottom - top) + " px high" };
                var taken = Take(Seen[Seen.Count - 1].Tone, scale / 100.0);
                taken.Behind = Behind();
                return taken;
            }
        }

        static byte[] From(string path, long offset, out long end) {
            end = offset;
            try {
                using (var file = File.Open(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete)) {
                    if (file.Length <= offset) return new byte[0];
                    file.Seek(offset, SeekOrigin.Begin);
                    var bytes = new byte[file.Length - offset];
                    int got = 0, now;
                    while (got < bytes.Length && (now = file.Read(bytes, got, bytes.Length - got)) > 0) got += now;
                    Array.Resize(ref bytes, got);
                    end = offset + got;
                    return bytes;
                }
            } catch (IOException) { return new byte[0]; }
        }

        static void Follow(string log, long offset) {
            string rotated = Path.Combine(Path.GetDirectoryName(log), Path.GetFileNameWithoutExtension(log) + ".1.log");
            var rest = new List<byte>();
            while (!stop) {
                long end;
                var file = new FileInfo(log);
                // The app began a new one: first what the old one had left.
                if (file.Exists && file.Length < offset) { rest.AddRange(From(rotated, offset, out end)); offset = 0; }
                rest.AddRange(From(log, offset, out end));
                offset = end;
                int line = rest.LastIndexOf((byte)'\n');
                string text = "";
                if (line >= 0) { text = Encoding.UTF8.GetString(rest.GetRange(0, line).ToArray()); rest.RemoveRange(0, line + 1); }
                lock (Gate) {
                    var now = DateTime.UtcNow;
                    if (line >= 0) foreach (string one in text.Split('\n')) Heard(one, now);
                    Look(now);
                }
                Thread.Sleep(100);
            }
        }

        public static void Start(string log, long offset) {
            stop = false; failed = null;
            thread = new Thread(() => { try { Follow(log, offset); } catch (Exception error) { failed = error.ToString(); } });
            thread.IsBackground = true;
            thread.Start();
        }

        // Every look seen. What ended the thread before its time, if anything
        // did, is in Failed: then nothing after that was seen.
        public static IslandLook[] Stop() {
            stop = true;
            if (thread != null) thread.Join(5000);
            return All();
        }
        public static IslandLook[] All() { lock (Gate) return Seen.ToArray(); }
        public static string Failed { get { return failed; } }
    }
}
