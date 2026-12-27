// How far apart two pictures of the dock are, block by block (look-round.ps1,
// KD-514): the median of 8 x 8 pixels is the ground, whatever letters stand
// on it.
using System;

namespace KaleoCi
{
    public static class Bars
    {
        static double Linear(byte part)
        {
            double v = part / 255.0;
            return v <= 0.04045 ? v / 12.92 : Math.Pow((v + 0.055) / 1.055, 2.4);
        }

        static double[] Light(byte[] picture, int width, int height)
        {
            int wide = width / 8, high = height / 8;
            var light = new double[wide * high];
            var block = new double[64];
            for (int n = 0; n < light.Length; n++)
            {
                for (int i = 0; i < 64; i++)
                {
                    int at = ((n / wide * 8 + i / 8) * width + n % wide * 8 + i % 8) * 4;
                    block[i] = 0.2126 * Linear(picture[at + 2]) + 0.7152 * Linear(picture[at + 1]) + 0.0722 * Linear(picture[at]);
                }
                Array.Sort(block);
                light[n] = (block[31] + block[32]) / 2;
            }
            return light;
        }

        /// <summary>
        /// The blocks more than `most` to 1 apart: how many, the farthest,
        /// and the first and last x (-1 with none). `leaveOut` has pairs of
        /// columns on screen that don't count. 4 bytes a pixel, top row first.
        /// </summary>
        public static double[] Apart(byte[] one, byte[] other, int width, int height, int left, double most, int[] leaveOut)
        {
            double[] a = Light(one, width, height), b = Light(other, width, height);
            int wide = width / 8;
            double count = 0, far = 1, first = -1, last = -1;
            for (int n = 0; n < a.Length; n++)
            {
                int x = left + n % wide * 8;
                bool leave = false;
                for (int i = 0; i + 1 < leaveOut.Length; i += 2) leave |= x + 8 > leaveOut[i] && x < leaveOut[i + 1];
                if (leave) continue;
                double apart = (Math.Max(a[n], b[n]) + 0.05) / (Math.Min(a[n], b[n]) + 0.05);
                far = Math.Max(far, apart);
                if (apart <= most) continue;
                count++;
                if (first < 0 || x < first) first = x;
                last = Math.Max(last, x);
            }
            return new[] { count, far, first, last };
        }

        /// <summary>How far two colours (red, green, blue) are apart in light: 1 is none.</summary>
        public static double Contrast(int[] one, int[] other)
        {
            Func<int[], double> light = c => 0.2126 * Linear((byte)c[0]) + 0.7152 * Linear((byte)c[1]) + 0.0722 * Linear((byte)c[2]);
            double a = light(one), b = light(other);
            return (Math.Max(a, b) + 0.05) / (Math.Min(a, b) + 0.05);
        }

        /// <summary>The middle red, green and blue: the ground, whatever little stands on it.</summary>
        public static int[] Ground(byte[] picture)
        {
            var middle = new int[3];
            for (int part = 0; part < 3; part++)
            {
                var all = new byte[picture.Length / 4];
                for (int i = 0; i < all.Length; i++) all[i] = picture[i * 4 + 2 - part];
                Array.Sort(all);
                middle[part] = all[all.Length / 2];
            }
            return middle;
        }

        /// <summary>
        /// How a sign or a text stands out from what is right around its
        /// strokes, 2 to 5 pixels off: the middle of that, and its worst
        /// tenth. `lightInk`: a dock in Dark. 4 bytes a pixel, top row first.
        /// </summary>
        public static double[] Sign(byte[] picture, int width, int height, bool lightInk)
        {
            var light = new double[width * height];
            for (int n = 0; n < light.Length; n++)
            {
                double v = 0.2126 * Linear(picture[n * 4 + 2]) + 0.7152 * Linear(picture[n * 4 + 1]) + 0.0722 * Linear(picture[n * 4]);
                light[n] = lightInk ? v : -v;
            }
            var sorted = (double[])light.Clone();
            Array.Sort(sorted);
            double ink = sorted[(int)((sorted.Length - 1) * 0.985)], from = (sorted[sorted.Length / 2] + ink) / 2;
            var around = new System.Collections.Generic.List<double>();
            for (int y = 0; y < height; y++)
            {
                for (int x = 0; x < width; x++)
                {
                    int near = 99;
                    for (int dy = -5; dy <= 5 && near > 2; dy++)
                    {
                        for (int dx = -5; dx <= 5; dx++)
                        {
                            int ox = x + dx, oy = y + dy;
                            if (ox < 0 || oy < 0 || ox >= width || oy >= height || light[oy * width + ox] <= from) continue;
                            near = Math.Min(near, Math.Max(Math.Abs(dx), Math.Abs(dy)));
                        }
                    }
                    if (near > 2 && near <= 5) around.Add(light[y * width + x]);
                }
            }
            if (around.Count == 0) return new double[] { 1, 1 };
            around.Sort();
            return new[] { To(ink, around[around.Count / 2]), To(ink, around[(int)((around.Count - 1) * 0.9)]) };
        }

        static double To(double a, double b)
        {
            a = Math.Abs(a);
            b = Math.Abs(b);
            return (Math.Max(a, b) + 0.05) / (Math.Min(a, b) + 0.05);
        }
    }
}
