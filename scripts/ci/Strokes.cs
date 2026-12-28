using System;
using System.Collections.Generic;

namespace KaleoCi {
    // How sharp a line of text is drawn. A letter's upright stroke goes from
    // the ground to the ink in one pixel where the text stands on a whole
    // screen pixel. Where its layer stands on a part of one it is blended
    // sideways, and no step is that large. Lines that lie flat stay sharp
    // either way, so they say whether it is this fault or a blur.
    public static class Strokes {
        // A box with nothing but the text and its even ground, as rows of
        // 32 bit BGRA. Gives the ink's distance from the ground (0 to 255),
        // the largest steps from one pixel to the next as a share of it,
        // sideways and downwards, and how many of the sideways steps are
        // over 0.7. All 0 where nothing stands out.
        public static double[] Read(byte[] bgra, int w, int h, int stride) {
            var light = new double[w * h];
            for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
                int at = y * stride + x * 4;
                light[y * w + x] = 0.2126 * bgra[at + 2] + 0.7152 * bgra[at + 1] + 0.0722 * bgra[at];
            }
            var sorted = (double[])light.Clone();
            Array.Sort(sorted);
            double middle = sorted[sorted.Length / 2], low = sorted[(int)(sorted.Length * 0.01)], high = sorted[(int)(sorted.Length * 0.99)];
            double ink = Math.Abs((middle - low > high - middle ? low : high) - middle);
            if (ink < 1) return new double[] { 0, 0, 0, 0 };
            List<double> across = new List<double>(), down = new List<double>();
            for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
                if (x + 1 < w) Add(across, Math.Abs(light[y * w + x + 1] - light[y * w + x]) / ink);
                if (y + 1 < h) Add(down, Math.Abs(light[(y + 1) * w + x] - light[y * w + x]) / ink);
            }
            if (across.Count < 20 || down.Count < 20) return new double[] { 0, 0, 0, 0 };
            return new[] { ink, Top(across), Top(down), across.FindAll(step => step > 0.7).Count / (double)across.Count };
        }
        static void Add(List<double> steps, double step) { if (step > 0.15) steps.Add(step); }
        static double Top(List<double> steps) {
            steps.Sort();
            int count = Math.Max(4, steps.Count / 20);
            double sum = 0;
            for (int i = steps.Count - count; i < steps.Count; i++) sum += steps[i];
            return sum / count;
        }

        // Upright strokes of two pixels, and the same half a pixel aside:
        // what the check must call sharp and soft.
        public static double[] Drawn(bool aside) {
            const int w = 80, h = 20;
            var picture = new byte[w * h * 4];
            for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
                Func<int, double> at = c => y >= 4 && y < 16 && (c % 8 == 2 || c % 8 == 3) ? 30 : 220;
                byte value = (byte)(aside ? (at(x) + at(x + 1)) / 2 : at(x));
                for (int c = 0; c < 4; c++) picture[(y * w + x) * 4 + c] = value;
            }
            return Read(picture, w, h, w * 4);
        }
    }
}
