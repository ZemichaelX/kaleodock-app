// The popups' corners, for the CI scripts (corners.ps1): what is just
// outside each rounded corner of a popup, against the same pixels with the
// popup closed (B, G, R, unused a pixel, grabbed by corners.ps1). Only the
// popup's own soft shadow may differ there.
using System;
using System.Text;

namespace KaleoCi {
    public static class Corners {
        // The normal distribution's CDF (Abramowitz and Stegun 7.1.26).
        static double Phi(double z) {
            double x = Math.Abs(z) / Math.Sqrt(2);
            double t = 1 / (1 + 0.3275911 * x);
            double erf = 1 - ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496735) * t + 0.254829592) * t * Math.Exp(-x * x);
            return z >= 0 ? 0.5 * (1 + erf) : 0.5 * (1 - erf);
        }

        /// <summary>
        /// Judges the four corners of a card of <paramref name="w"/> x
        /// <paramref name="h"/> px with corners of <paramref name="r"/> px,
        /// grabbed open and closed (each <paramref name="w"/> wide). The
        /// pixels at least 1.5 px outside the rounding may only be darker
        /// than closed by the shared glass shadow (Figma 389:20361: 0, 12,
        /// blur 32, at most 71/255), bounded as if the card had square
        /// corners (more shadow than the real one), plus 12 for noise; never
        /// lighter by more than 12. Returns the bad pixels per corner (top
        /// left, top right, bottom right, bottom left); <paramref name="detail"/>
        /// says the worst one in each.
        /// </summary>
        public static int[] Judge(byte[] open, byte[] closed, int w, int h, int r, double scale, out string detail) {
            double sigma = 16 * scale;
            double dy = Math.Round(12 * scale);
            const double most = 71.0 / 255;
            var bad = new int[4];
            var text = new StringBuilder();
            for (int corner = 0; corner < 4; corner++) {
                double worst = 0;
                string worstAt = "";
                int seen = 0;
                for (int a = 0; a < r; a++) {
                    for (int b = 0; b < r; b++) {
                        double cx = a + 0.5 - r, cy = b + 0.5 - r;
                        if (Math.Sqrt(cx * cx + cy * cy) < r + 1.5) continue;
                        int x = (corner == 1 || corner == 2) ? w - 1 - a : a;
                        int y = (corner >= 2) ? h - 1 - b : b;
                        seen++;
                        double px = x + 0.5, py = y + 0.5;
                        double mask = (Phi(px / sigma) - Phi((px - w) / sigma)) * (Phi((py - dy) / sigma) - Phi((py - h - dy) / sigma));
                        double allowed = most * mask;
                        int i = (y * w + x) * 4;
                        bool off = false;
                        for (int c = 0; c < 3; c++) {
                            double d = closed[i + c] - open[i + c];
                            double over = Math.Max(-d - 12, d - (allowed * closed[i + c] + 12));
                            if (over > 0) off = true;
                            if (over > worst) {
                                worst = over;
                                worstAt = string.Format("{0},{1} closed #{2:X2}{3:X2}{4:X2} open #{5:X2}{6:X2}{7:X2} shadow up to {8:0.000}",
                                    x, y, closed[i + 2], closed[i + 1], closed[i], open[i + 2], open[i + 1], open[i], allowed);
                            }
                        }
                        if (off) bad[corner]++;
                    }
                }
                text.AppendFormat("{0}: {1} of {2} off{3}; ", new[] { "top left", "top right", "bottom right", "bottom left" }[corner], bad[corner], seen,
                    worst > 0 ? string.Format(", worst {0:0} over at {1}", worst, worstAt) : "");
            }
            detail = text.ToString();
            return bad;
        }
    }
}
