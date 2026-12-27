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
    }
}
