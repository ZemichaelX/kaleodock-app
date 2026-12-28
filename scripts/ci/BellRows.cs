// How much stands on the notifications panel's card in one frame of a narrow
// strip of it (glitches.ps1, Watch-BellList, KD-640): the strip begins in the
// card's empty padding and runs over the list. An empty list is the padding
// carried on: nothing stands out from it.
using System;

namespace KaleoCi
{
    public static class BellRows
    {
        /// <summary>
        /// How far the columns from `from` on stand out from the strip's
        /// bare ones (from 0, `bare` wide), row by row: the mean distance, 0
        /// to 255.
        /// </summary>
        public static double Look(byte[] f, int width, int height, int bare, int from)
        {
            double off = 0;
            for (int y = 0; y < height; y++)
            {
                double rb = 0, rg = 0, rr = 0;
                for (int x = 0; x < bare; x++)
                {
                    int i = (y * width + x) * 4;
                    rb += f[i]; rg += f[i + 1]; rr += f[i + 2];
                }
                rb /= bare; rg /= bare; rr /= bare;
                double line = 0;
                for (int x = from; x < width; x++)
                {
                    int i = (y * width + x) * 4;
                    line += (Math.Abs(f[i] - rb) + Math.Abs(f[i + 1] - rg) + Math.Abs(f[i + 2] - rr)) / 3;
                }
                off += line / (width - from);
            }
            return off / height;
        }

        /// <summary>The mean distance between two frames of the strip, 0 to 255.</summary>
        public static double Apart(byte[] a, byte[] b)
        {
            double sum = 0;
            for (int i = 0; i + 3 < a.Length; i += 4)
            {
                sum += Math.Abs(a[i] - b[i]) + Math.Abs(a[i + 1] - b[i + 1]) + Math.Abs(a[i + 2] - b[i + 2]);
            }
            return sum / (a.Length / 4 * 3);
        }
    }
}
