// Watches the screen frame by frame while the pointer crosses the dock's
// edge (design.ps1, Test-EdgeCrossings). GDI only, so it compiles with no
// extra assemblies: each grab copies one composed frame of an area of the
// screen into a bitmap we own, and every grab is scored against a frame
// taken at rest. The worst frame is kept for the log.
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;

namespace KaleoCi
{
    public static class Frames
    {
        [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr hwnd);
        [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr hwnd, IntPtr dc);
        [DllImport("user32.dll")] static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
        [DllImport("user32.dll")] static extern int GetSystemMetrics(int index);
        [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
        [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc, IntPtr obj);
        [DllImport("gdi32.dll")] static extern bool BitBlt(IntPtr dest, int x, int y, int w, int h, IntPtr src, int sx, int sy, uint rop);
        [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr obj);
        [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
        [DllImport("gdi32.dll")] static extern bool GdiFlush();
        [DllImport("gdi32.dll")] static extern IntPtr CreateDIBSection(IntPtr dc, ref Header header, uint usage, out IntPtr bits, IntPtr section, uint offset);

        [StructLayout(LayoutKind.Sequential)]
        struct Header
        {
            public uint Size;
            public int Width, Height;
            public ushort Planes, BitCount;
            public uint Compression, SizeImage;
            public int XPerMeter, YPerMeter;
            public uint ColoursUsed, ColoursImportant;
        }

        /// <summary>Copies one area of the screen, top row first, 4 bytes a pixel (B, G, R, unused).</summary>
        public sealed class Grabber : IDisposable
        {
            readonly IntPtr screen, memory, bitmap, previous, bits;
            public readonly int X, Y, Width, Height;

            public Grabber(int x, int y, int width, int height)
            {
                X = x; Y = y; Width = width; Height = height;
                screen = GetDC(IntPtr.Zero);
                memory = CreateCompatibleDC(screen);
                var header = new Header { Size = 40, Width = width, Height = -height, Planes = 1, BitCount = 32 };
                bitmap = CreateDIBSection(screen, ref header, 0, out bits, IntPtr.Zero, 0);
                previous = SelectObject(memory, bitmap);
            }

            public byte[] Grab()
            {
                BitBlt(memory, 0, 0, Width, Height, screen, X, Y, 0x00CC0020); // SRCCOPY
                GdiFlush();
                var copy = new byte[Width * Height * 4];
                Marshal.Copy(bits, copy, 0, copy.Length);
                return copy;
            }

            public void Dispose()
            {
                SelectObject(memory, previous);
                DeleteObject(bitmap);
                DeleteDC(memory);
                ReleaseDC(IntPtr.Zero, screen);
            }
        }

        public sealed class Result
        {
            public int Grabs, Crossings, FromIdle, WorstGrab;
            public double Milliseconds;
            /// <summary>Time spent grabbing, the waits away from the dock left out.</summary>
            public double WatchedMilliseconds;
            /// <summary>Largest share of the watched pixels that changed from rest, 0 to 1.</summary>
            public double WorstMoved;
            /// <summary>Largest drop in the icons' brightness from rest, 0 to 1.</summary>
            public double WorstDimmed;
            /// <summary>What the move score reads for the rest frame shifted up by the room: proof the check can see a jump.</summary>
            public double ShiftSeen;
            public byte[] Rest, Worst;
        }

        // Pixels whose largest channel differs by more than this count as changed.
        const int Changed = 24;

        static double MovedShare(byte[] rest, byte[] frame, int width, int[] area)
        {
            int changed = 0, total = 0;
            for (int y = area[1]; y < area[3]; y++)
            {
                for (int x = area[0]; x < area[2]; x++)
                {
                    int i = (y * width + x) * 4;
                    int d = Math.Max(Math.Abs(rest[i] - frame[i]), Math.Max(Math.Abs(rest[i + 1] - frame[i + 1]), Math.Abs(rest[i + 2] - frame[i + 2])));
                    if (d > Changed) changed++;
                    total++;
                }
            }
            return total == 0 ? 0 : (double)changed / total;
        }

        static double Brightness(byte[] frame, int width, int[] boxes)
        {
            double sum = 0;
            int count = 0;
            for (int b = 0; b + 3 < boxes.Length; b += 4)
            {
                for (int y = boxes[b + 1]; y < boxes[b + 3]; y++)
                {
                    for (int x = boxes[b]; x < boxes[b + 2]; x++)
                    {
                        int i = (y * width + x) * 4;
                        sum += 0.0722 * frame[i] + 0.7152 * frame[i + 1] + 0.2126 * frame[i + 2];
                        count++;
                    }
                }
            }
            return count == 0 ? 0 : sum / count;
        }

        static void PointerTo(int x, int y)
        {
            int w = GetSystemMetrics(0), h = GetSystemMetrics(1);
            uint nx = (uint)Math.Round(x * 65535.0 / (w - 1));
            uint ny = (uint)Math.Round(y * 65535.0 / (h - 1));
            mouse_event(0x8001, nx, ny, 0, UIntPtr.Zero); // MOVE | ABSOLUTE
        }

        /// <summary>
        /// Crosses the dock's edge `crossings` times, in from (outX, outY) to
        /// (inX, inY) and back out, grabbing the area (x, y, width, height)
        /// all the while. `watched` is the area scored for movement and
        /// `boxes` the icons scored for brightness, both as left, top, right,
        /// bottom in the grabbed area's pixels. Every `idleEvery`th crossing
        /// starts after `idleMs` away, so the dock comes back from its idle
        /// memory level. `shift` is how far up the room would move the dock.
        /// </summary>
        public static Result Watch(int x, int y, int width, int height, int[] watched, int[] boxes,
            int inX, int inY, int outX, int outY, int crossings, int holdMs, int idleEvery, int idleMs, int shift)
        {
            var result = new Result();
            var clock = Stopwatch.StartNew();
            using (var grabber = new Grabber(x, y, width, height))
            {
                PointerTo(outX, outY);
                Thread.Sleep(1000);
                byte[] rest = grabber.Grab();
                result.Rest = rest;
                double restBright = Brightness(rest, width, boxes);

                var shifted = new byte[rest.Length];
                for (int row = 0; row < height; row++)
                {
                    int from = Math.Min(row + shift, height - 1);
                    Buffer.BlockCopy(rest, from * width * 4, shifted, row * width * 4, width * 4);
                }
                result.ShiftSeen = MovedShare(rest, shifted, width, watched);
                double worstScore = 0;

                Action<int> watch = ms =>
                {
                    var span = Stopwatch.StartNew();
                    while (span.ElapsedMilliseconds < ms)
                    {
                        byte[] frame = grabber.Grab();
                        result.Grabs++;
                        double moved = MovedShare(rest, frame, width, watched);
                        double dimmed = restBright <= 0 ? 0 : (restBright - Brightness(frame, width, boxes)) / restBright;
                        result.WorstMoved = Math.Max(result.WorstMoved, moved);
                        result.WorstDimmed = Math.Max(result.WorstDimmed, dimmed);
                        double score = moved + Math.Max(0, dimmed);
                        if (result.Worst == null || score > worstScore)
                        {
                            worstScore = score;
                            result.Worst = frame;
                            result.WorstGrab = result.Grabs;
                        }
                    }
                    result.WatchedMilliseconds += span.Elapsed.TotalMilliseconds;
                };
                Action<int, int, int, int> glide = (x0, y0, x1, y1) =>
                {
                    for (int i = 1; i <= 6; i++)
                    {
                        PointerTo(x0 + (x1 - x0) * i / 6, y0 + (y1 - y0) * i / 6);
                        watch(8);
                    }
                };

                for (int n = 0; n < crossings; n++)
                {
                    if (idleEvery > 0 && n % idleEvery == 0 && n > 0)
                    {
                        Thread.Sleep(idleMs);
                        result.FromIdle++;
                    }
                    glide(outX, outY, inX, inY);
                    watch(holdMs);
                    glide(inX, inY, outX, outY);
                    // The room is clipped away 320 ms after the pointer leaves.
                    watch(holdMs + 400);
                    result.Crossings++;
                }
            }
            result.Milliseconds = clock.Elapsed.TotalMilliseconds;
            return result;
        }
    }
}
