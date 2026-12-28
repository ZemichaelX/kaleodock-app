// How far apart two pictures of the dock are, block by block (look-round.ps1,
// KD-514): the median of 8 x 8 pixels is the ground, whatever letters stand
// on it.
using System;
using System.Collections.Generic;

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

        /// <summary>
        /// How strongly upright stripes, 6 pixels from one to the next, show
        /// at each column: the lightest less the darkest there, all rows.
        /// </summary>
        public static double[] Stripes(byte[] picture, int width, int height)
        {
            var shows = new double[width];
            for (int x = 0; x < width; x++)
            {
                double all = 0;
                for (int y = 0; y < height; y++)
                {
                    int least = 255, most = 0;
                    for (int near = Math.Max(0, x - 3); near < Math.Min(width, x + 3); near++)
                    {
                        int green = picture[(y * width + near) * 4 + 1];
                        least = Math.Min(least, green);
                        most = Math.Max(most, green);
                    }
                    all += most - least;
                }
                shows[x] = all / height;
            }
            return shows;
        }

        /// <summary>
        /// Where the patch around `sign` begins and ends, by where the stripes
        /// show again by half of what is `usual`; -1 where they do right at
        /// the sign, up to `reach` pixels from its middle.
        /// </summary>
        public static int[] Patch(double[] shows, double usual, int sign, int reach)
        {
            Func<int, int> end = way =>
            {
                int x = sign + way * reach;
                if (x < 0 || x >= shows.Length || shows[x] > usual / 2) return -1;
                while (x + way >= 0 && x + way < shows.Length && shows[x + way] <= usual / 2) x += way;
                return x;
            };
            return new[] { end(-1), end(1) };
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

        // Pixels to the nearest 0, a step in any direction being one.
        static void Spread(int[] far, int wide, int high)
        {
            for (int y = 0; y < high; y++)
                for (int x = 0; x < wide; x++)
                    for (int d = 0; d < 4; d++)
                    {
                        int nx = x + (d == 0 ? -1 : d - 2), ny = y - (d == 0 ? 0 : 1);
                        if (nx >= 0 && nx < wide && ny >= 0) far[y * wide + x] = Math.Min(far[y * wide + x], far[ny * wide + nx] + 1);
                    }
            for (int y = high - 1; y >= 0; y--)
                for (int x = wide - 1; x >= 0; x--)
                    for (int d = 0; d < 4; d++)
                    {
                        int nx = x + (d == 0 ? 1 : d - 2), ny = y + (d == 0 ? 0 : 1);
                        if (nx >= 0 && nx < wide && ny < high) far[y * wide + x] = Math.Min(far[y * wide + x], far[ny * wide + nx] + 1);
                    }
        }

        /// <summary>
        /// Whether an icon's picture, not a name alone, lies behind a place: a
        /// square of 8 pixels in it that is all unlike the bare desk. No letter
        /// of a name fills one (KD-579).
        /// </summary>
        public static bool Solid(byte[] desk, byte[] bare, int wide, int left, int top, int right, int bottom)
        {
            for (int y = top; y + 8 <= bottom; y++)
                for (int x = left; x + 8 <= right; x++)
                {
                    bool all = true;
                    for (int v = y; all && v < y + 8; v++)
                        for (int u = x; all && u < x + 8; u++)
                        {
                            int i = (v * wide + u) * 4, most = 0;
                            for (int c = 0; c < 3; c++) most = Math.Max(most, Math.Abs(desk[i + c] - bare[i + c]));
                            all = most > 12;
                        }
                    if (all) return true;
                }
            return false;
        }

        /// <summary>
        /// How far (of 255) the ground right round a text or a button, 3 to 7
        /// pixels off it, is from the same over the bare desk: 0 on clear
        /// glass, more where a box or a patch lies (KD-576). Where the desk
        /// behind isn't bare it isn't counted; -1 where nothing is left.
        /// </summary>
        public static int Round(byte[] with, byte[] without, byte[] bareWith, byte[] bareWithout, int wide, int high, int left, int top, int right, int bottom)
        {
            var far = new List<int>();
            for (int y = Math.Max(0, top - 7); y < Math.Min(high, bottom + 7); y++)
                for (int x = Math.Max(0, left - 7); x < Math.Min(wide, right + 7); x++)
                {
                    if (x >= left - 3 && x < right + 3 && y >= top - 3 && y < bottom + 3) continue;
                    int i = (y * wide + x) * 4, most = 0, here = 0;
                    for (int c = 0; c < 3; c++)
                    {
                        most = Math.Max(most, Math.Abs(without[i + c] - bareWithout[i + c]));
                        here = Math.Max(here, Math.Abs(with[i + c] - bareWith[i + c]));
                    }
                    if (most <= 6) far.Add(here);
                }
            far.Sort();
            return far.Count < 20 ? -1 : far[far.Count / 2];
        }

        /// <summary>
        /// How far (of 255) a soft patch is from the glass's own ground where
        /// neither a letter nor anything behind it lies (KD-586): over icons
        /// against over the bare desk, where both desks are alike 2 pixels
        /// round and the bare pictures agree. Says the furthest that 20 pixels
        /// have, its sign (lighter is plus), and the middle of those pixels.
        /// </summary>
        public static int[] Cloud(byte[] with, byte[] without, byte[][] bareWith, byte[] bareWithout, int wide, int high)
        {
            var all = new List<int[]>();
            for (int y = 2; y < high - 2; y++)
                for (int x = 2; x < wide - 2; x++)
                {
                    bool bare = true;
                    for (int v = -2; bare && v <= 2; v++)
                        for (int u = -2; bare && u <= 2; u++)
                        {
                            int j = ((y + v) * wide + x + u) * 4;
                            for (int c = 0; c < 3; c++) if (Math.Abs(without[j + c] - bareWithout[j + c]) > 4) bare = false;
                        }
                    int i = (y * wide + x) * 4, sum = 0;
                    for (int c = 0; bare && c < 3; c++)
                    {
                        for (int n = 1; n < bareWith.Length; n++) if (Math.Abs(bareWith[n][i + c] - bareWith[0][i + c]) > 4) bare = false;
                        sum += with[i + c] - bareWith[0][i + c];
                    }
                    if (bare) all.Add(new[] { sum / 3, x, y });
                }
            if (all.Count < 20) return new[] { 0, 0, 0, 0 };
            all.Sort((a, b) => Math.Abs(b[0]).CompareTo(Math.Abs(a[0])));
            int atX = 0, atY = 0;
            for (int n = 0; n < 20; n++) { atX += all[n][1]; atY += all[n][2]; }
            return new[] { all[19][0], atX / 20, atY / 20, all.Count };
        }

        /// <summary>
        /// How much of what lies behind a glass shows through it, pixel by
        /// pixel (KD-570). Four pictures of one place: the glass over icons,
        /// the icons alone, the glass over the bare desk (a few, as its bars
        /// move) and the bare desk. What the glass itself draws is what it
        /// draws over the bare desk; it and `near` pixels round it are left
        /// out, for the clear part `reach` pixels. Says, in this order: pixels
        /// known, how much shows through at its clearest (0 to 1), pixels on a
        /// hard edge of a cover, those edges' left, top, right and bottom,
        /// pixels known beyond `reach`, those of them that are covered, and
        /// pixels in which an icon lies behind. An edge is a line: pixels that
        /// touch 11 others at least, one after the other, not single ones where
        /// two pictures aren't quite alike. Last, for a glass that is denser as a
        /// whole: how much shows through at 5 and at 95 of a hundred of those
        /// pixels beyond `reach`, and how far (of 255) the ground there is from
        /// the glass over the bare desk, at the same two. `later` is the glass over the icons
        /// once more, or null: what has moved between the two is its content.
        /// </summary>
        public static double[] Through(byte[] with, byte[] without, byte[][] bareWith, byte[] bareWithout, int wide, int high, int radius, int near, int reach, byte[] later) { return Through(with, without, bareWith, bareWithout, wide, high, radius, near, reach, later, null, null); }
        // `only`: left, top, right and bottom of the part whose covered pixels
        // are counted. `boxes` takes each patch or box found, where the bare
        // desk lies behind it: left, top, right, bottom, its pixels, and how
        // many of an icon's lie within those four sides (KD-576).
        public static double[] Through(byte[] with, byte[] without, byte[][] bareWith, byte[] bareWithout, int wide, int high, int radius, int near, int reach, byte[] later, int[] only, List<int[]> boxes)
        {
            int all = wide * high;
            var middle = new int[3];
            // The glass itself, just inside its upper and lower rim: open, the
            // Island's own tiles cover more than half of it.
            for (int c = 0; c < 3; c++)
            {
                var one = new List<int>();
                foreach (int row in new[] { 4, 5, 6, high - 7, high - 6, high - 5 })
                    for (int x = radius; x < wide - radius; x++) one.Add(bareWith[0][(row * wide + x) * 4 + c] - bareWithout[(row * wide + x) * 4 + c]);
                one.Sort();
                middle[c] = one[one.Count / 2];
            }
            var far = new int[all];
            var still = new int[all];
            for (int i = 0; i < all; i++)
            {
                far[i] = still[i] = 1 << 20;
                foreach (var shot in bareWith)
                    for (int c = 0; c < 3; c++)
                        if (Math.Abs(shot[i * 4 + c] - bareWithout[i * 4 + c] - middle[c]) > 14) far[i] = Math.Min(far[i], 0);
                still[i] = far[i];
                // The song's bars and a clock move: 8 more round those.
                foreach (var shot in bareWith)
                    for (int c = 0; c < 3; c++)
                        if (Math.Abs(shot[i * 4 + c] - bareWith[0][i * 4 + c]) > 6) far[i] = -8;
                if (later == null) continue;
                bool moved = far[i] < 0;
                for (int c = 0; c < 3; c++) moved |= Math.Abs(later[i * 4 + c] - with[i * 4 + c]) > 6;
                if (moved) { far[i] = -8; still[i] = 0; }
            }
            Spread(far, wide, high);
            Spread(still, wide, high);
            // Through: an icon behind, how much of it shows. Off: the bare desk
            // behind, how far the glass is from itself over the bare desk.
            var through = new double[all];
            var off = new int[all][];
            var clear = new List<double>();
            int icons = 0, known = 0;
            for (int y = 0; y < high; y++)
                for (int x = 0; x < wide; x++)
                {
                    int i = y * wide + x;
                    through[i] = double.NaN;
                    double dx = Math.Max(0, Math.Max(radius - x - 0.5, x + 0.5 - wide + radius)), dy = Math.Max(0, Math.Max(radius - y - 0.5, y + 0.5 - high + radius));
                    // Its rim is part of its look, and outside it is no glass.
                    if (x < 3 || y < 3 || x >= wide - 3 || y >= high - 3 || dx * dx + dy * dy > (radius - 3) * (radius - 3) || far[i] <= near) continue;
                    int size = 0, most = 0, dot = 0, sum = 0;
                    var is_ = new int[3];
                    for (int c = 0; c < 3; c++)
                    {
                        int behind = without[i * 4 + c] - bareWithout[i * 4 + c];
                        is_[c] = with[i * 4 + c] - bareWith[0][i * 4 + c];
                        size += behind * behind;
                        dot += behind * is_[c];
                        sum += Math.Abs(behind);
                        most = Math.Max(most, Math.Abs(behind));
                    }
                    if (sum >= 90) { through[i] = (double)dot / size; icons++; known++; clear.Add(through[i]); }
                    else if (most <= 6) { off[i] = is_; known++; }
                }
            clear.Sort();
            double best = clear.Count == 0 ? 0 : clear[(int)(0.95 * (clear.Count - 1))];
            var edges = new bool[all];
            var shows = new List<double>();
            var grounds = new List<double>();
            int hard = 0, left = wide, top = high, right = -1, bottom = -1, beyond = 0, covered = 0;
            for (int y = 1; y < high - 1; y++)
                for (int x = 1; x < wide - 1; x++)
                {
                    int i = y * wide + x;
                    bool edge = false;
                    foreach (int step in new[] { 1, wide })
                    {
                        int a = i - step, b = i + step;
                        if (!double.IsNaN(through[a]) && !double.IsNaN(through[b]) && best > 0.05) edge |= Math.Abs(through[a] - through[b]) >= 0.35 * best;
                        if (off[a] != null && off[b] != null)
                            for (int c = 0; c < 3; c++) edge |= Math.Abs(off[a][c] - off[b][c]) >= 9;
                    }
                    edges[i] = edge;
                    if (still[i] <= reach) continue;
                    if (only != null && (x < only[0] || y < only[1] || x >= only[2] || y >= only[3])) continue;
                    if (!double.IsNaN(through[i])) { beyond++; shows.Add(through[i]); if (through[i] < 0.75 * best) covered++; }
                    else if (off[i] != null)
                    {
                        int most = Math.Max(Math.Abs(off[i][0]), Math.Max(Math.Abs(off[i][1]), Math.Abs(off[i][2])));
                        beyond++;
                        grounds.Add(most);
                        if (most > 8) covered++;
                    }
                }
            for (int first = 0; first < all; first++)
            {
                if (!edges[first]) continue;
                edges[first] = false;
                var line = new List<int> { first };
                for (int n = 0; n < line.Count; n++)
                    foreach (int step in new[] { -wide - 1, -wide, -wide + 1, -1, 1, wide - 1, wide, wide + 1 })
                        if (edges[line[n] + step]) { edges[line[n] + step] = false; line.Add(line[n] + step); }
                if (line.Count < 12) continue;
                hard += line.Count;
                foreach (int i in line) { left = Math.Min(left, i % wide); right = Math.Max(right, i % wide); top = Math.Min(top, i / wide); bottom = Math.Max(bottom, i / wide); }
            }
            if (boxes != null)
            {
                // Letters and what else stands in a box take it apart: they are
                // gone through, clear glass is not. Two pictures of the same
                // are the same to the pixel, so 3 is enough here.
                var one = new bool[all];
                var pass = new bool[all];
                for (int i = 0; i < all; i++)
                {
                    one[i] = off[i] != null && Math.Max(Math.Abs(off[i][0]), Math.Max(Math.Abs(off[i][1]), Math.Abs(off[i][2]))) > 3;
                    int x = i % wide, y = i / wide;
                    double dx = Math.Max(0, Math.Max(radius - x - 0.5, x + 0.5 - wide + radius)), dy = Math.Max(0, Math.Max(radius - y - 0.5, y + 0.5 - high + radius));
                    bool inside = x >= 3 && y >= 3 && x < wide - 3 && y < high - 3 && dx * dx + dy * dy <= (radius - 3) * (radius - 3);
                    if (!inside) continue;
                    int size = 0, dot = 0, most = 0, differs = 0;
                    for (int c = 0; c < 3; c++)
                    {
                        int behind = without[i * 4 + c] - bareWithout[i * 4 + c], here = with[i * 4 + c] - bareWith[0][i * 4 + c];
                        size += behind * behind;
                        dot += behind * here;
                        most = Math.Max(most, Math.Abs(behind));
                        differs = Math.Max(differs, Math.Abs(here));
                    }
                    // Between two boxes the clear glass is as over the bare
                    // desk, or a name shows through it: no way across.
                    pass[i] = one[i] || (most <= 6 ? differs > 3 || still[i] <= 0 : dot < 0.4 * size);
                }
                for (int first = 0; first < all; first++)
                {
                    if (!one[first]) continue;
                    pass[first] = false;
                    var part = new List<int> { first };
                    int l = wide, t = high, r = -1, b = -1, seen = 0;
                    for (int n = 0; n < part.Count; n++)
                    {
                        int x = part[n] % wide, y = part[n] / wide;
                        if (one[part[n]])
                        {
                            one[part[n]] = false;
                            seen++;
                            l = Math.Min(l, x); r = Math.Max(r, x); t = Math.Min(t, y); b = Math.Max(b, y);
                        }
                        for (int v = Math.Max(0, y - 1); v <= Math.Min(high - 1, y + 1); v++)
                            for (int u = Math.Max(0, x - 1); u <= Math.Min(wide - 1, x + 1); u++)
                                if (pass[v * wide + u]) { pass[v * wide + u] = false; part.Add(v * wide + u); }
                    }
                    // A line one or a few pixels wide is a rim, not a box.
                    if (seen < 100 || r - l < 8 || b - t < 8) continue;
                    int its = 0;
                    for (int y = t; y <= b; y++)
                        for (int x = l; x <= r; x++)
                        {
                            int sum = 0;
                            for (int c = 0; c < 3; c++) sum += Math.Abs(without[(y * wide + x) * 4 + c] - bareWithout[(y * wide + x) * 4 + c]);
                            if (sum >= 60) its++;
                        }
                    boxes.Add(new[] { l, t, r, b, seen, its });
                }
            }
            shows.Sort();
            grounds.Sort();
            Func<List<double>, double, double> at = (list, part) => list.Count < 20 ? double.NaN : list[(int)(part * (list.Count - 1))];
            return new[] { known, best, hard, left, top, right, bottom, beyond, covered, (double)icons, at(shows, 0.05), at(shows, 0.95), at(grounds, 0.05), at(grounds, 0.95) };
        }

        /// <summary>
        /// Whether what stands on a place's ground is lighter than it (1) or
        /// darker (-1), by all that is off its middle by more than 30, and
        /// how far; 0 where nothing is. On a mid grey, too, where "light" as
        /// such says nothing (Alt+Tab's card over a dark wallpaper, KD-568).
        /// </summary>
        public static int InkSide(byte[] picture)
        {
            var all = new int[picture.Length / 4];
            for (int n = 0; n < all.Length; n++) all[n] = Grey(picture, n);
            var sorted = (int[])all.Clone();
            Array.Sort(sorted);
            int middle = sorted[sorted.Length / 2];
            long over = 0, under = 0;
            foreach (int one in all) { over += Math.Max(0, one - middle - 30); under += Math.Max(0, middle - one - 30); }
            return over.CompareTo(under) > 0 ? 1 : over < under ? -1 : 0;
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

        /// <summary>
        /// The dock's own ink and how it reads. Its own: as light (or as
        /// dark) as its ink is, and not so in `away`, the same place without
        /// the dock: the words of a page or a name behind don't count. Where
        /// the glass dims all that was so light behind it, whatever is that
        /// light now is its own, over a letter of the page too. Percent of
        /// the place, then its contrast against what is 2 to 5 pixels off,
        /// the middle and the worst tenth.
        /// </summary>
        public static double[] Own(byte[] picture, byte[] away, int width, int height, bool lightInk)
        {
            Func<byte[], int, int> at = (p, n) => (p[n * 4] + p[n * 4 + 1] + p[n * 4 + 2]) / 3;
            Func<int, bool> like = v => lightInk ? v >= 180 : v <= 90;
            var own = new bool[width * height];
            int behind = 0, still = 0;
            for (int n = 0; n < own.Length; n++)
            {
                if (!like(at(away, n))) continue;
                behind++;
                if (like(at(picture, n))) still++;
            }
            bool dimmed = 2 * still < behind;
            var ink = new System.Collections.Generic.List<double>();
            Func<int, double> light = n => 0.2126 * Linear(picture[n * 4 + 2]) + 0.7152 * Linear(picture[n * 4 + 1]) + 0.0722 * Linear(picture[n * 4]);
            for (int n = 0; n < own.Length; n++)
            {
                int now = at(picture, n), more = lightInk ? now - at(away, n) : at(away, n) - now;
                own[n] = like(now) && (dimmed || more >= 90);
                if (own[n]) ink.Add(light(n));
            }
            // Light ink next to a wallpaper that is nearly as light (Dark on
            // Chill), or dark next to one nearly as dark, is hardly lighter
            // than what was there: then it is what stands off its own ground.
            if (100.0 * ink.Count / own.Length < 2)
            {
                int[] ground = Ground(picture);
                int middle = (ground[0] + ground[1] + ground[2]) / 3;
                for (int n = 0; n < own.Length; n++)
                {
                    int now = at(picture, n), more = lightInk ? now - at(away, n) : at(away, n) - now, off = lightInk ? now - middle : middle - now;
                    if (own[n] || !like(now) || more < 40 || off < 80) continue;
                    own[n] = true;
                    ink.Add(light(n));
                }
            }
            double share = 100.0 * ink.Count / own.Length;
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
                            if (ox < 0 || oy < 0 || ox >= width || oy >= height || !own[oy * width + ox]) continue;
                            near = Math.Min(near, Math.Max(Math.Abs(dx), Math.Abs(dy)));
                        }
                    }
                    if (near > 2 && near <= 5) around.Add(light(y * width + x));
                }
            }
            if (around.Count == 0) return new double[] { share, 1, 1 };
            ink.Sort();
            around.Sort();
            double has = ink[ink.Count / 2];
            double worst = around[(int)((around.Count - 1) * (lightInk ? 0.9 : 0.1))];
            return new[] { share, To(has, around[around.Count / 2]), To(has, worst) };
        }

        /// <summary>
        /// The lines of text in a place, in any colour, each against what is
        /// right beside its strokes: top, height, percent of the line that is
        /// ink, contrast (the middle, then the worst tenth), 1 for light ink,
        /// the ink's red, green and blue, and last the contrast of the letters
        /// as they are drawn, soft edges and all. What stood out just as much
        /// before (`away`, the same place without the window) is not its own.
        /// None where nothing stands out: a text that can't be seen at all.
        /// </summary>
        public static double[][] Lines(byte[] picture, byte[] away, int width, int height)
        {
            double[][] dark = Side(picture, away, width, height, false), light = Side(picture, away, width, height, true);
            // Letters with a shade of the other kind around them stand out
            // both ways: they read by the stronger one.
            Func<double[][], double> best = lines => { double most = 0; foreach (double[] line in lines) most = Math.Max(most, line[3]); return most; };
            return best(light) > best(dark) ? light : dark;
        }

        static double[][] Side(byte[] picture, byte[] away, int width, int height, bool lightInk)
        {
            double[] off = Offs(picture, away, width, height, lightInk);
            var rows = new int[height];
            for (int y = 0; y < height; y++) for (int x = 0; x < width; x++) if (off[y * width + x] > 0) rows[y]++;
            var lines = new System.Collections.Generic.List<double[]>();
            int from = -1, empty = 0;
            for (int y = 0; y <= height; y++)
            {
                if (y < height && rows[y] > 0) { if (from < 0) from = y; empty = 0; continue; }
                if (from < 0) continue;
                // A gap of one row is an i's dot or an accent.
                if (y < height && ++empty < 2) continue;
                double[] line = Line(picture, off, width, height, from, y < height ? y - empty + 1 : height - empty, lightInk);
                if (line != null) lines.Add(line);
                from = -1;
                empty = 0;
            }
            return lines.ToArray();
        }

        static int Grey(byte[] p, int n) { return (int)Math.Round(0.2126 * p[n * 4 + 2] + 0.7152 * p[n * 4 + 1] + 0.0722 * p[n * 4]); }

        // How far each pixel is off its ground towards the ink's side: 0
        // where it isn't by 24 or more, or was already without the window.
        static double[] Offs(byte[] picture, byte[] away, int width, int height, bool lightInk)
        {
            var now = new int[width * height];
            var was = new int[now.Length];
            for (int n = 0; n < now.Length; n++) { now[n] = Grey(picture, n); was[n] = Grey(away, n); }
            var a = (int[])now.Clone();
            var b = (int[])was.Clone();
            Array.Sort(a);
            Array.Sort(b);
            int ground = a[a.Length / 2], before = b[b.Length / 2];
            // How much of what lies behind the glass lets through, 0 to 1: a
            // light letter over a white document is Kaleo's own, though the
            // place was as light without it ("Default" in Alt+Tab, 3.0 where
            // it has 7; run 52147527286). Where nothing much lies behind there
            // is nothing to tell it by, and nothing to take off.
            var shares = new System.Collections.Generic.List<double>();
            for (int n = 0; n < now.Length; n++) if (Math.Abs(was[n] - before) >= 40) shares.Add((double)(now[n] - ground) / (was[n] - before));
            shares.Sort();
            double through = shares.Count < 20 ? 1 : Math.Max(0, Math.Min(1, shares[shares.Count / 2]));
            var off = new double[now.Length];
            for (int n = 0; n < now.Length; n++)
            {
                double far = lightInk ? now[n] - ground : ground - now[n], had = through * (lightInk ? was[n] - before : before - was[n]);
                if (far >= 24 && far - had >= 16) off[n] = far;
            }
            return off;
        }

        static double[] Line(byte[] picture, double[] off, int width, int height, int top, int bottom, bool lightInk)
        {
            if (bottom - top < 4) return null;
            var far = new System.Collections.Generic.List<double>();
            for (int n = top * width; n < bottom * width; n++) if (off[n] > 0) far.Add(off[n]);
            if (far.Count < 6) return null;
            far.Sort();
            double full = far[(int)((far.Count - 1) * 0.95)];
            Func<int, double> light = n => 0.2126 * Linear(picture[n * 4 + 2]) + 0.7152 * Linear(picture[n * 4 + 1]) + 0.0722 * Linear(picture[n * 4]);
            var ink = new System.Collections.Generic.List<int>();
            for (int n = top * width; n < bottom * width; n++) if (off[n] >= 0.9 * full) ink.Add(n);
            ink.Sort((x, y) => light(x).CompareTo(light(y)));
            int middle = ink[ink.Count / 2];
            double has = light(middle);
            var around = new System.Collections.Generic.List<double>();
            for (int y = top; y < bottom; y++)
            {
                for (int x = 0; x < width; x++)
                {
                    int near = 99;
                    for (int dy = -4; dy <= 4 && near > 1; dy++)
                    {
                        for (int dx = -4; dx <= 4; dx++)
                        {
                            int ox = x + dx, oy = y + dy;
                            if (ox < 0 || oy < 0 || ox >= width || oy >= height || off[oy * width + ox] <= 0) continue;
                            near = Math.Min(near, Math.Max(Math.Abs(dx), Math.Abs(dy)));
                        }
                    }
                    if (near > 1 && near <= 4) around.Add(light(y * width + x));
                }
            }
            if (around.Count == 0) return null;
            around.Sort();
            double worst = around[(int)((around.Count - 1) * (lightInk ? 0.9 : 0.1))];
            // As Own takes a dock's sign: every pixel at least half as strong
            // as the strongest is ink, and the middle one of them counts.
            var drawn = new System.Collections.Generic.List<double>();
            for (int n = top * width; n < bottom * width; n++) if (off[n] >= 0.5 * full) drawn.Add(light(n));
            drawn.Sort();
            return new[] { top, bottom - top, 100.0 * far.Count / ((bottom - top) * width), To(has, around[around.Count / 2]), To(has, worst), lightInk ? 1 : 0, picture[middle * 4 + 2], picture[middle * 4 + 1], picture[middle * 4], To(drawn[drawn.Count / 2], around[around.Count / 2]) };
        }

        /// <summary>
        /// A line of text piece by piece (KD-564): the worst contrast of any
        /// piece `piece` pixels wide, where in the line it begins, and how
        /// well what lies under the letters is known: the middle miss, of 255.
        /// The middle of a whole line says nothing of a dark seam behind two
        /// of its letters. What is under the letters comes from the picture
        /// without the window, through the glass as it is beside them: each
        /// colour now is a straight line of what it was. `ink` is the line's
        /// own colour, as Line gives it. Null where no piece has letters.
        /// </summary>
        public static double[] Pieces(byte[] picture, byte[] away, int width, int height, int top, int high, double[] ink, int piece)
        {
            var fit = new double[3][];
            var use = new System.Collections.Generic.List<int>();
            for (int n = 0; n < width * height; n++) use.Add(n);
            // Letters are the few that miss most: left out, twice over.
            for (int pass = 0; pass < 4; pass++)
            {
                for (int c = 0; c < 3; c++) fit[c] = Straight(picture, away, use, 2 - c);
                var miss = new double[width * height];
                for (int n = 0; n < miss.Length; n++) for (int c = 0; c < 3; c++) miss[n] = Math.Max(miss[n], Math.Abs(picture[n * 4 + 2 - c] - fit[c][0] * away[n * 4 + 2 - c] - fit[c][1]));
                var order = (double[])miss.Clone();
                Array.Sort(order);
                double most = Math.Max(6, order[(int)(order.Length * (pass < 2 ? 0.6 : 0.5))] * 2);
                use.Clear();
                for (int n = 0; n < miss.Length; n++) if (miss[n] <= most) use.Add(n);
                if (use.Count < 40) return null;
            }
            Func<int, int, double> under = (n, c) => Math.Max(0, Math.Min(255, fit[c][0] * away[n * 4 + 2 - c] + fit[c][1]));
            var off = new System.Collections.Generic.List<double>();
            foreach (int n in use) off.Add(Math.Abs(0.2126 * (picture[n * 4 + 2] - under(n, 0)) + 0.7152 * (picture[n * 4 + 1] - under(n, 1)) + 0.0722 * (picture[n * 4] - under(n, 2))));
            off.Sort();
            double own = 0.2126 * ink[0] + 0.7152 * ink[1] + 0.0722 * ink[2];
            // How far of the way to its ink a drawn letter is: the line's
            // middle, so a thin letter alone makes no piece worse.
            var way = new System.Collections.Generic.List<double>();
            var where = new System.Collections.Generic.List<int>();
            for (int n = top * width; n < (top + high) * width; n++)
            {
                double was = 0.2126 * under(n, 0) + 0.7152 * under(n, 1) + 0.0722 * under(n, 2), now = 0.2126 * picture[n * 4 + 2] + 0.7152 * picture[n * 4 + 1] + 0.0722 * picture[n * 4];
                // Half of the way at least, as Line's drawn letters.
                if (Math.Abs(own - was) < 24 || (now - was) / (own - was) < 0.5) continue;
                way.Add(Math.Min(1, (now - was) / (own - was)));
                where.Add(n);
            }
            if (way.Count == 0) return null;
            way.Sort();
            double has = way[way.Count / 2];
            double[] worst = null;
            for (int x = 0; x < width; x += piece / 2)
            {
                var below = new System.Collections.Generic.List<double[]>();
                foreach (int n in where) if (n % width >= x && n % width < x + piece) below.Add(new[] { under(n, 0), under(n, 1), under(n, 2) });
                // A comma or a letter's edge alone tells nothing.
                if (below.Count < 2 * piece) continue;
                Func<double[], double> light = c => 0.2126 * Linear((byte)c[0]) + 0.7152 * Linear((byte)c[1]) + 0.0722 * Linear((byte)c[2]);
                below.Sort((one, other) => light(one).CompareTo(light(other)));
                double[] its = below[below.Count / 2];
                var drawn = new double[3];
                for (int c = 0; c < 3; c++) drawn[c] = its[c] + has * (ink[c] - its[c]);
                double reads = To(light(drawn), light(its));
                if (worst == null || reads < worst[0]) worst = new[] { reads, x, off[off.Count / 2] };
            }
            return worst;
        }

        static double[] Straight(byte[] picture, byte[] away, System.Collections.Generic.List<int> use, int at)
        {
            double x = 0, y = 0, xx = 0, xy = 0;
            foreach (int n in use) { double a = away[n * 4 + at], p = picture[n * 4 + at]; x += a; y += p; xx += a * a; xy += a * p; }
            double count = use.Count, spread = count * xx - x * x;
            // Nearly one colour behind: no slope to tell.
            double slope = spread < 4 * count * count ? 0 : Math.Max(0, Math.Min(1.2, (count * xy - x * y) / spread));
            return new[] { slope, (y - slope * x) / count };
        }

        /// <summary>
        /// A sign drawn in an accent colour: its contrast against what is right
        /// beside it, the sign being the most coloured 4 percent of the
        /// picture, then its red, green and blue and those beside it. For a
        /// sign on a ground that has shades of its own, where the strongest
        /// step in brightness is not the sign.
        /// </summary>
        public static double[] Accent(byte[] pixels, int width, int height)
        {
            int count = width * height;
            var depth = new int[count];
            var order = new int[count];
            for (int i = 0; i < count; i++)
            {
                int b = pixels[i * 4], g = pixels[i * 4 + 1], r = pixels[i * 4 + 2];
                depth[i] = Math.Max(r, Math.Max(g, b)) - Math.Min(r, Math.Min(g, b));
                order[i] = i;
            }
            Array.Sort(order, (one, other) => depth[other].CompareTo(depth[one]));
            int most = Math.Max(8, count / 25);
            var ink = new int[3];
            var beside = new System.Collections.Generic.List<int>[] { new System.Collections.Generic.List<int>(), new System.Collections.Generic.List<int>(), new System.Collections.Generic.List<int>() };
            int half = depth[order[most - 1]] / 2;
            for (int i = 0; i < most; i++)
            {
                int at = order[i];
                for (int c = 0; c < 3; c++) ink[c] += pixels[at * 4 + 2 - c];
                int x = at % width, y = at / width;
                for (int far = -6; far <= 6; far++)
                {
                    if (far > -3 && far < 3 || x + far < 0 || x + far >= width) continue;
                    int next = y * width + x + far;
                    if (depth[next] >= Math.Max(half, 8)) continue;
                    for (int c = 0; c < 3; c++) beside[c].Add(pixels[next * 4 + 2 - c]);
                }
            }
            var ground = new int[3];
            for (int c = 0; c < 3; c++)
            {
                ink[c] /= most;
                if (beside[c].Count == 0) return null;
                beside[c].Sort();
                ground[c] = beside[c][beside[c].Count / 2];
            }
            return new double[] { Contrast(ink, ground), ink[0], ink[1], ink[2], ground[0], ground[1], ground[2] };
        }

        /// <summary>
        /// Percent of the squares of `block` pixels that in this frame are
        /// neither as they were before a change, nor as they are after it, nor
        /// between the two: a flash. A fade from the one to the other has
        /// none. `slack`: how far off, of 255, still counts as one of them.
        /// </summary>
        public static double Strays(byte[] frame, byte[] before, byte[] after, int width, int height, int block, int slack)
        {
            int all = 0, stray = 0;
            for (int y = 0; y + block <= height; y += block)
            {
                for (int x = 0; x + block <= width; x += block)
                {
                    all++;
                    bool off = false;
                    for (int c = 0; c < 3 && !off; c++)
                    {
                        int now = 0, was = 0, is_ = 0;
                        for (int dy = 0; dy < block; dy++)
                        {
                            for (int dx = 0; dx < block; dx++)
                            {
                                int n = ((y + dy) * width + x + dx) * 4 + c;
                                now += frame[n]; was += before[n]; is_ += after[n];
                            }
                        }
                        int room = slack * block * block;
                        off = now < Math.Min(was, is_) - room || now > Math.Max(was, is_) + room;
                    }
                    if (off) stray++;
                }
            }
            return all == 0 ? 0 : 100.0 * stray / all;
        }

        /// <summary>
        /// How far the words behind a text stand out around it: where they are
        /// is known from the same place without the window (`away`), and there
        /// the picture is held against the rest of the place. The text's own
        /// strokes lie on some of them, seldom on three of four: so the
        /// quarter that stands out least decides. 0 where nothing with an edge lies behind.
        /// </summary>
        public static double Through(byte[] picture, byte[] away)
        {
            int many = away.Length / 4;
            var was = new int[many];
            for (int n = 0; n < many; n++) was[n] = Grey(away, n);
            var sorted = (int[])was.Clone();
            Array.Sort(sorted);
            int ground = sorted[many / 2];
            int far = Math.Max(sorted[many - 1 - many / 100] - ground, ground - sorted[many / 100]);
            if (far < 60) return 0;
            var words = new System.Collections.Generic.List<double>();
            var rest = new System.Collections.Generic.List<double>();
            for (int n = 0; n < many; n++)
            {
                int off = Math.Abs(was[n] - ground);
                double light = 0.2126 * Linear(picture[n * 4 + 2]) + 0.7152 * Linear(picture[n * 4 + 1]) + 0.0722 * Linear(picture[n * 4]);
                if (off >= 0.7 * far) words.Add(light); else if (off <= 0.1 * far) rest.Add(light);
            }
            if (words.Count < many / 50 || rest.Count < many / 5) return 0;
            rest.Sort();
            double plain = rest[rest.Count / 2];
            var stands = words.ConvertAll(one => To(one, plain));
            stands.Sort();
            return stands[stands.Count / 4];
        }

        /// <summary>
        /// How far an icon's NAME stands out behind a text, 1 where it can't be
        /// seen and 0 where none lies there. The letters of names are known
        /// from the desk with and without its icons; a picture of an icon (its
        /// blocks of 8 pixels, as in Solid) and the text's own letters, known
        /// from the bare desk, are left out. Each pixel of a name counts by the
        /// lesser of two: against the same place over the bare desk, so that a
        /// patch over a bright wallpaper is none, and against what lies right
        /// beside it, so that a clock's new figure is none (KD-462, KD-576).
        /// </summary>
        public static double Named(byte[] there, byte[] away, byte[] bare, byte[] empty, int wide, int high, int left, int top, int right, int bottom)
        {
            const int around = 12;
            int l = Math.Max(0, left - around), t = Math.Max(0, top - around), w = Math.Min(wide, right + around) - l, h = Math.Min(high, bottom + around) - t;
            left = Math.Max(0, left) - l; right = Math.Min(wide, right) - l; top = Math.Max(0, top) - t; bottom = Math.Min(high, bottom) - t;
            var off = new int[w * h];
            var ink = new bool[w * h];
            var not = new bool[w * h];
            // Right at the letters, 5 pixels off them: a text's place, a
            // button's or that of three lines above all, is wider than they are.
            var near = new bool[w * h];
            var now = new double[w * h];
            var was = new double[w * h];
            var inner = new System.Collections.Generic.List<double>();
            for (int y = 0; y < h; y++)
                for (int x = 0; x < w; x++)
                {
                    int n = y * w + x, i = ((y + t) * wide + x + l) * 4;
                    for (int k = 0; k < 3; k++) off[n] = Math.Max(off[n], Math.Abs(away[i + k] - empty[i + k]));
                    now[n] = 0.2126 * Linear(there[i + 2]) + 0.7152 * Linear(there[i + 1]) + 0.0722 * Linear(there[i]);
                    was[n] = 0.2126 * Linear(bare[i + 2]) + 0.7152 * Linear(bare[i + 1]) + 0.0722 * Linear(bare[i]);
                    if (x >= left && x < right && y >= top && y < bottom) inner.Add(was[n]);
                }
            if (inner.Count == 0) return 0;
            inner.Sort();
            double ground = inner[inner.Count / 2];
            for (int n = 0; n < ink.Length; n++) ink[n] = To(was[n], ground) > 1.6;
            // No letters over the bare desk: told to Windows and not drawn (the
            // open Island's own texts while it is only hovered).
            int drawn = 0;
            for (int y = top; y < bottom; y++) for (int x = left; x < right; x++) if (ink[y * w + x]) drawn++;
            if (drawn < Math.Max(4, inner.Count / 100)) return 0;
            for (int y = 0; y < h; y++)
                for (int x = 0; x < w; x++)
                {
                    bool block = x + 8 <= w && y + 8 <= h;
                    for (int v = y; block && v < y + 8; v++)
                        for (int u = x; block && u < x + 8; u++) block = off[v * w + u] > 12;
                    if (block)
                        for (int v = Math.Max(0, y - 3); v < Math.Min(h, y + 11); v++)
                            for (int u = Math.Max(0, x - 3); u < Math.Min(w, x + 11); u++) not[v * w + u] = true;
                    if (ink[y * w + x])
                        for (int v = Math.Max(0, y - 1); v <= Math.Min(h - 1, y + 1); v++)
                            for (int u = Math.Max(0, x - 1); u <= Math.Min(w - 1, x + 1); u++) not[v * w + u] = true;
                    if (ink[y * w + x])
                        for (int v = Math.Max(0, y - 5); v <= Math.Min(h - 1, y + 5); v++)
                            for (int u = Math.Max(0, x - 5); u <= Math.Min(w - 1, x + 5); u++) near[v * w + u] = true;
                }
            int most = 0;
            for (int y = top; y < bottom; y++)
                for (int x = left; x < right; x++)
                    if (!not[y * w + x] && near[y * w + x]) most = Math.Max(most, off[y * w + x]);
            double least = Math.Max(24, 0.6 * most);
            int letters = 0;
            var stands = new System.Collections.Generic.List<double>();
            for (int y = top; y < bottom; y++)
                for (int x = left; x < right; x++)
                {
                    int n = y * w + x;
                    if (not[n] || !near[n] || off[n] < least) continue;
                    letters++;
                    var beside = new System.Collections.Generic.List<double>();
                    for (int v = Math.Max(0, y - 3); v <= Math.Min(h - 1, y + 3); v++)
                        for (int u = Math.Max(0, x - 3); u <= Math.Min(w - 1, x + 3); u++)
                            if (off[v * w + u] <= 12) beside.Add(now[v * w + u]);
                    if (beside.Count < 4) continue;
                    beside.Sort();
                    stands.Add(Math.Min(To(now[n], was[n]), To(now[n], beside[beside.Count / 2])));
                }
            if (letters < Math.Max(8, inner.Count / 200) || stands.Count < 8) return 0;
            stands.Sort();
            return stands[(int)(0.8 * (stands.Count - 1))];
        }

        /// <summary>
        /// How far from a column the next upright edge is, a panel's rim: one
        /// that nearly every row has from 5 above the text to 5 below. Letters
        /// never fill that height, but a large text beside a small one does:
        /// the columns from skip[0] to skip[1], skip[2] to skip[3] and so on
        /// are other texts and are passed over. -1 without a rim.
        /// </summary>
        public static int Rim(byte[] picture, int width, int x, int top, int bottom, int step, int most, int[] skip)
        {
            top = Math.Max(0, top - 5); bottom = Math.Min(picture.Length / 4 / width, bottom + 5);
            for (int far = 1; far <= most; far++)
            {
                int now = x + far * step, was = now - 2 * step, up = 0, down = 0;
                bool over = false;
                for (int i = 0; i + 1 < skip.Length; i += 2) if (now >= skip[i] - 2 && now <= skip[i + 1] + 2) over = true;
                if (over) continue;
                if (now < 0 || now >= width || was < 0 || was >= width) return -1;
                for (int y = top; y < bottom; y++)
                {
                    int off = Grey(picture, y * width + now) - Grey(picture, y * width + was);
                    if (off >= 4) up++; else if (off <= -4) down++;
                }
                if (Math.Max(up, down) >= 0.9 * (bottom - top)) return far;
            }
            return -1;
        }

        /// <summary>
        /// Whether a strip with no ink in it is one ground from end to end: no
        /// three columns side by side off its middle by more than 24. Between
        /// two tiles lies a gap, so what goes on past one is no panel.
        /// </summary>
        public static bool OneGround(byte[] picture, int width, int left, int right, int top, int bottom)
        {
            var columns = new int[right - left];
            for (int x = left; x < right; x++)
            {
                int sum = 0;
                for (int y = top; y < bottom; y++) sum += Grey(picture, y * width + x);
                columns[x - left] = sum / (bottom - top);
            }
            var sorted = (int[])columns.Clone();
            Array.Sort(sorted);
            int middle = sorted[sorted.Length / 2], off = 0;
            foreach (int one in columns)
            {
                off = Math.Abs(one - middle) > 24 ? off + 1 : 0;
                if (off >= 3) return false;
            }
            return true;
        }

        /// <summary>
        /// The first and the last column between two rims in which ink stands,
        /// in the rows from top to bottom: 50 darker than the middle of the
        /// place, or lighter for a light ink. -1 and -1 without any.
        /// </summary>
        public static int[] InkEnds(byte[] picture, int width, int left, int right, int top, int bottom, bool lightInk)
        {
            var all = new int[256];
            int many = 0;
            for (int y = top; y < bottom; y++) for (int x = left; x < right; x++) { all[Grey(picture, y * width + x)]++; many++; }
            int ground = 0;
            for (int seen = all[0]; seen < many / 2; seen += all[++ground]) { }
            int first = -1, last = -1;
            for (int x = left; x < right; x++)
                for (int y = top; y < bottom; y++)
                {
                    int off = Grey(picture, y * width + x) - ground;
                    if ((lightInk ? off : -off) < 50) continue;
                    if (first < 0) first = x;
                    last = x;
                    break;
                }
            return new[] { first, last };
        }

        /// <summary>
        /// Percent of the pixels with a tint on them: a colour, but fainter
        /// than an app's or a cover's own. Of the middle colour of 8 by 4 pixels,
        /// for Windows gives a page's letters coloured edges, left the one and
        /// right the other, and those are no tint.
        /// </summary>
        public static double Tinted(byte[] picture, int width)
        {
            int high = picture.Length / 4 / width, many = 0, all = 0;
            for (int top = 0; top + 4 <= high; top += 4)
                for (int left = 0; left + 8 <= width; left += 8)
                {
                    int one = 0, two = 0, three = 0;
                    for (int y = top; y < top + 4; y++)
                        for (int x = left; x < left + 8; x++)
                        {
                            int n = (y * width + x) * 4;
                            one += picture[n]; two += picture[n + 1]; three += picture[n + 2];
                        }
                    int far = (Math.Max(one, Math.Max(two, three)) - Math.Min(one, Math.Min(two, three))) / 32;
                    all++;
                    if (far >= 14 && far < 120) many++;
                }
            return all == 0 ? 0 : 100.0 * many / all;
        }

        /// <summary>Percent of the pixels that have a colour, not a grey: an app's icon has them, a letter doesn't.</summary>
        public static double Colourful(byte[] picture)
        {
            int many = 0;
            for (int n = 0; n < picture.Length; n += 4)
            {
                int most = Math.Max(picture[n], Math.Max(picture[n + 1], picture[n + 2])), least = Math.Min(picture[n], Math.Min(picture[n + 1], picture[n + 2]));
                if (most - least >= 40) many++;
            }
            return 400.0 * many / picture.Length;
        }

        /// <summary>
        /// How much a glass covers of what lies behind it, in percent, and how
        /// far it moves it on average, in percent of black to white. The first
        /// from how much weaker light and dark behind it differ through it, so
        /// -1 where all behind it is of one tone.
        /// </summary>
        public static double[] Covers(byte[] picture, byte[] away)
        {
            int many = away.Length / 4;
            double was = 0, is_ = 0, off = 0;
            for (int n = 0; n < many; n++) { was += Grey(away, n); is_ += Grey(picture, n); off += Math.Abs(Grey(picture, n) - Grey(away, n)); }
            was /= many;
            is_ /= many;
            double both = 0, own = 0;
            for (int n = 0; n < many; n++) { double far = Grey(away, n) - was; both += far * (Grey(picture, n) - is_); own += far * far; }
            return new[] { own / many < 36 ? -1 : 100 * (1 - both / own), 100 * off / many / 255 };
        }

        // How much of a picture isn't as it is in another one, in percent.
        public static double Unlike(byte[] picture, byte[] other) { return Unlike(picture, other, 40); }
        public static double Unlike(byte[] picture, byte[] other, int least)
        {
            int many = 0;
            for (int n = 0; n < picture.Length; n += 4)
            {
                if (Math.Max(Math.Abs(picture[n] - other[n]), Math.Max(Math.Abs(picture[n + 1] - other[n + 1]), Math.Abs(picture[n + 2] - other[n + 2]))) >= least) many++;
            }
            return 400.0 * many / picture.Length;
        }
        /// <summary>
        /// Percent of the pixels that are 80 and more lighter (or darker)
        /// than the ground around them, and not so in `away`: a letter's
        /// strokes, also in a film with half the screen's pixels.
        /// </summary>
        public static double Strokes(byte[] picture, byte[] away, bool lightInk)
        {
            int[] ground = Ground(picture);
            int middle = (ground[0] + ground[1] + ground[2]) / 3, many = 0;
            for (int n = 0; n < picture.Length; n += 4)
            {
                int now = (picture[n] + picture[n + 1] + picture[n + 2]) / 3, was = (away[n] + away[n + 1] + away[n + 2]) / 3;
                int off = lightInk ? now - middle : middle - now, more = lightInk ? now - was : was - now;
                if (off >= 80 && more >= 40) many++;
            }
            return 400.0 * many / picture.Length;
        }

        /// <summary>
        /// A ring near the middle of a square picture (up to 3 pixels off): in
        /// 72 directions what stands out most within 1.5 pixels of its radius,
        /// against the middle colour inside it. The contrast that half of them
        /// have, and the one that nine tenths have.
        /// </summary>
        public static double[] Ring(byte[] picture, int side, double radius)
        {
            var best = new double[] { 1, 1 };
            for (int down = -3; down <= 3; down++)
                for (int right = -3; right <= 3; right++)
                {
                    double[] one = RingAt(picture, side, radius, (side - 1) / 2.0 + right, (side - 1) / 2.0 + down);
                    if (one[0] > best[0]) best = one;
                }
            return best;
        }
        static double[] RingAt(byte[] picture, int side, double radius, double cx, double cy)
        {
            Func<int, double> light = n => 0.2126 * Linear(picture[n * 4 + 2]) + 0.7152 * Linear(picture[n * 4 + 1]) + 0.0722 * Linear(picture[n * 4]);
            var inside = new System.Collections.Generic.List<double>();
            for (int y = 0; y < side; y++)
                for (int x = 0; x < side; x++)
                    if (Math.Sqrt((x - cx) * (x - cx) + (y - cy) * (y - cy)) < radius - 4) inside.Add(light(y * side + x));
            inside.Sort();
            double ground = inside[inside.Count / 2];
            var stands = new double[72];
            for (int a = 0; a < 72; a++)
            {
                double way = a * Math.PI / 36;
                stands[a] = 1;
                for (double r = radius - 1.5; r <= radius + 1.5; r += 0.5)
                {
                    int x = (int)Math.Round(cx + r * Math.Cos(way)), y = (int)Math.Round(cy + r * Math.Sin(way));
                    if (x >= 0 && y >= 0 && x < side && y < side) stands[a] = Math.Max(stands[a], To(light(y * side + x), ground));
                }
            }
            Array.Sort(stands);
            return new[] { stands[36], stands[7] };
        }

        /// <summary>
        /// The part of such a ring from one angle to another, in degrees from
        /// its top, clockwise: the middle contrast of what lies on it.
        /// </summary>
        public static double RingPart(byte[] picture, int side, double radius, double from, double to)
        {
            Func<int, double> light = n => 0.2126 * Linear(picture[n * 4 + 2]) + 0.7152 * Linear(picture[n * 4 + 1]) + 0.0722 * Linear(picture[n * 4]);
            double middle = (side - 1) / 2.0;
            var inside = new System.Collections.Generic.List<double>();
            for (int y = 0; y < side; y++)
                for (int x = 0; x < side; x++)
                    if (Math.Sqrt((x - middle) * (x - middle) + (y - middle) * (y - middle)) < radius - 4) inside.Add(light(y * side + x));
            inside.Sort();
            double ground = inside[inside.Count / 2];
            var stands = new System.Collections.Generic.List<double>();
            for (double turn = from; turn <= to; turn += 2)
            {
                double way = (turn - 90) * Math.PI / 180, most = 1;
                for (double r = radius - 2.5; r <= radius + 2.5; r += 0.5)
                {
                    int x = (int)Math.Round(middle + r * Math.Cos(way)), y = (int)Math.Round(middle + r * Math.Sin(way));
                    if (x >= 0 && y >= 0 && x < side && y < side) most = Math.Max(most, To(light(y * side + x), ground));
                }
                stands.Add(most);
            }
            stands.Sort();
            return stands[stands.Count / 2];
        }

        static double To(double a, double b)
        {
            a = Math.Abs(a);
            b = Math.Abs(b);
            return (Math.Max(a, b) + 0.05) / (Math.Min(a, b) + 0.05);
        }
    }
}
