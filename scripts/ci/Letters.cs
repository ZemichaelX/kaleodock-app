using System;
using System.Collections.Generic;

namespace KaleoCi {
    // How well a text reads in a picture of the screen: its letters against
    // the pixels right around them, whatever makes those what they are, the
    // glass, the soft help behind the letters or what shows through. The
    // glass alone, as the app's log counts it, knows nothing of the help.
    public static class Letters {
        static double Linear(int v) {
            double c = v / 255.0;
            return c <= 0.04045 ? c / 12.92 : Math.Pow((c + 0.055) / 1.055, 2.4);
        }
        static double Contrast(double a, double b) { return (Math.Max(a, b) + 0.05) / (Math.Min(a, b) + 0.05); }
        static double Quantile(List<double> of, double q) {
            of.Sort();
            return of[(int)Math.Round((of.Count - 1) * q)];
        }
        static bool[] Grow(bool[] mask, int w, int h) {
            var grown = new bool[mask.Length];
            for (int y = 0; y < h; y++) for (int x = 0; x < w; x++)
                for (int j = Math.Max(0, y - 1); j <= Math.Min(h - 1, y + 1) && !grown[y * w + x]; j++)
                    for (int i = Math.Max(0, x - 1); i <= Math.Min(w - 1, x + 1); i++)
                        if (mask[j * w + i]) { grown[y * w + x] = true; break; }
            return grown;
        }

        // A box with nothing but the text and its background in it, as rows
        // of 32 bit BGRA. lightInk: whether the letters are the light part.
        // Gives, for the worst spot, one as wide as the box is high: the
        // contrast, and how much what lies behind the letters stands out
        // there, the lightest against the darkest right around them (1 is
        // even ground). 0 and 0 where no letters are found.
        public static double[] Read(byte[] bgra, int w, int h, int stride, bool lightInk) {
            var light = new double[w * h];
            for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
                int at = y * stride + x * 4;
                light[y * w + x] = 0.2126 * Linear(bgra[at + 2]) + 0.7152 * Linear(bgra[at + 1]) + 0.0722 * Linear(bgra[at]);
            }
            double ink = Quantile(new List<double>(light), lightInk ? 0.98 : 0.02);
            double middle = Quantile(new List<double>(light), 0.5);
            // Barely told apart, a letter's soft edge is as good as its core.
            bool plain = Contrast(ink, middle) > 3;
            var core = new bool[light.Length];
            for (int i = 0; i < core.Length; i++)
                core[i] = plain
                    ? Math.Abs(Math.Sqrt(light[i]) - Math.Sqrt(ink)) < 0.72 * Math.Abs(Math.Sqrt(middle) - Math.Sqrt(ink))
                    : Math.Abs(light[i] - ink) < 0.5 * Math.Abs(middle - ink);
            // Around the letters, past their soft edges.
            var edge = Grow(Grow(core, w, h), w, h);
            var near = Grow(Grow(Grow(edge, w, h), w, h), w, h);
            double worst = double.MaxValue, clutter = 0;
            for (int from = 0; from <= Math.Max(0, w - h); from += 2) {
                var spot = new List<double>();
                for (int y = 0; y < h; y++) for (int x = from; x < Math.Min(w, from + h); x++)
                    if (near[y * w + x] && !edge[y * w + x]) spot.Add(light[y * w + x]);
                if (spot.Count < 12) continue;
                clutter = Math.Max(clutter, Contrast(Quantile(spot, 0.95), Quantile(spot, 0.05)));
                worst = Math.Min(worst, Quantile(spot.ConvertAll(ground => Contrast(ground, ink)), 0.1));
            }
            return clutter > 0 ? new[] { worst, clutter } : new double[] { 0, 0 };
        }
    }
}
