# Prototype, needs numpy and Pillow. The dock's signs without a tile (search,
# arrow, language): python3 signs.py <folder of pictures> [part of a name]
# A sign's shape comes from a picture in which nothing lies behind it, since
# a name behind can have the very same colour. Then, in each picture: the
# sign's contrast to what is right beside its strokes at its worst quarter
# (limit 3; the language is a letter, so 4.5), and how much stands out behind
# it (limit 1.3).
import sys, glob, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from measure import *
# Name, the picture its shape is taken from, its box there, how far to look.
SIGNS = [('search', 'desktop-dark-09-all-minimised', (130, 1012, 156, 1038), 14),
         ('arrow', 'desktop-dark-09-all-minimised', (1356, 1012, 1381, 1037), 60),
         ('language', 'desktop-dark-09-all-minimised', (1420, 1015, 1437, 1034), 60)]
def lum(path): return L(np.asarray(Image.open(path).convert('RGB')).astype(float))
def shape(y, box):
    a = y[box[1]:box[3], box[0]:box[2]]; k = np.quantile(a, .99); g = np.sqrt(np.median(a))
    return np.clip((np.sqrt(a) - g) / (np.sqrt(k) - g), 0, 1)
def find(y, s, box, far):
    # The place where the picture is most like the sign, light or dark.
    t = s - s.mean(); best = (0, 0, 0)
    for dy in range(-3, 4):
        for dx in range(-far, far + 1):
            a = np.sqrt(y[box[1]+dy:box[3]+dy, box[0]+dx:box[2]+dx])
            if a.shape != s.shape: continue
            a = a - a.mean(); n = np.sqrt((a*a).sum() * (t*t).sum())
            c = (a*t).sum() / n if n > 1e-6 else 0
            if abs(c) > abs(best[0]): best = (c, dx, dy)
    return best
def judge(y, s, box, at, pad=4):
    c, dx, dy = at; m = np.pad(s, pad)
    a = y[box[1]+dy-pad:box[3]+dy+pad, box[0]+dx-pad:box[2]+dx+pad]
    if a.shape != m.shape: return None
    core = m > .8; mine = grow(m > .12, 2); near = grow(m > .12, 4) & ~mine
    k = np.median(a[core]); h, w = a.shape; out = []
    for ys in (slice(0, h//2), slice(h//2, h)):
        for xs in (slice(0, w//2), slice(w//2, w)):
            b = a[ys, xs][near[ys, xs]]
            if b.size > 11: out.append(np.quantile(cr(b, k), .1))
    b = a[grow(m > .12, 7) & ~mine]; q = np.quantile(b, [.05, .95])
    return min(out), (q[1]+.05) / (q[0]+.05), 'light' if c > 0 else 'dark'
def find_all_over(y, s):
    # For a picture that isn't the look round's: anywhere in it.
    w = np.lib.stride_tricks.sliding_window_view(np.sqrt(y), s.shape); t = s - s.mean(); best = (0, 0, 0)
    for r in range(0, w.shape[0]):
        a = w[r] - w[r].mean((1, 2), keepdims=True); n = np.sqrt((a*a).sum((1, 2)) * (t*t).sum())
        c = np.where(n > .05, (a*t).sum((1, 2)) / np.maximum(n, .05), 0); x = int(np.abs(c).argmax())
        if abs(c[x]) > abs(best[0]): best = (c[x], x, r)
    return best
def small(s, by):
    if by == 1: return s
    h, w = s.shape
    return np.asarray(Image.fromarray((s*255).astype('uint8')).resize((round(w*by), round(h*by)), Image.LANCZOS)).astype(float) / 255
# signs.py <pictures> [part of a name] [--shapes <the look round's pictures>] [--scale 0.8]
# With --shapes the pictures are another job's: a band or a whole screen, the
# signs anywhere in them. The shapes are drawn at 125 %; --scale 0.8 is 100 %.
if __name__ == '__main__':
    args = sys.argv[1:]
    def option(name, other):
        if name not in args: return other
        i = args.index(name); v = args[i+1]; del args[i:i+2]; return v
    other, by = option('--shapes', ''), float(option('--scale', '1'))
    where, part = args[0], args[1] if len(args) > 1 else ''
    shapes = [(n, shape(lum(f'{other or where}/{f}.jpg'), b), b, far) for n, f, b, far in SIGNS]
    if other:
        for f in sorted(glob.glob(f'{where}/*{part}*')):
            y = lum(f); said = []
            for n, s, b, far in shapes:
                s = small(s, by); at = find_all_over(y, s); r = judge(y, s, (0, 0, s.shape[1], s.shape[0]), at) if abs(at[0]) > .55 else None
                said.append(f'{n} not found ({abs(at[0]):.2f})' if r is None else f'{n} {r[2]} {r[0]:.2f} behind {r[1]:.2f} (like it {abs(at[0]):.2f}, at {at[1]},{at[2]})')
            print(os.path.basename(f), '|', ' | '.join(said))
        sys.exit()
    for f in sorted(glob.glob(f'{where}/*{part}*.jpg')):
        y = lum(f); said = []
        places = {n: find(y, s, b, far) for n, s, b, far in shapes}
        # Search never moves. Where a name hides it from this script while the
        # arrow is there, it is judged at its own place, marked with a star.
        if abs(places['search'][0]) < .55 < abs(places['arrow'][0]):
            places['search'] = (np.copysign(.55001, places['arrow'][0]), 0, 0)
        for n, s, b, far in shapes:
            at = places[n]
            # Without the arrow the dock is away.
            r = judge(y, s, b, at) if min(abs(at[0]), abs(places['arrow'][0])) > .55 else None
            # The language has a tile of its own, so only its contrast counts.
            if r and n == 'language': said.append(f'{n} {r[2]} {r[0]:.2f}'); continue
            said.append(f'{n} not found ({abs(at[0]):.2f})' if r is None else f'{n} {r[2]} {r[0]:.2f} behind {r[1]:.2f}' + ('*' if abs(at[0]) < .5501 else ''))
        print(os.path.basename(f)[:-4], '|', ' | '.join(said))
