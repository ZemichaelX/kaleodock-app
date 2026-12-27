# Needs numpy and Pillow. The three states the core chat named for KD-484, and
# their twins on Auto: every small text and sign of the widgets, the dock and
# the closed Island, from the look round's pictures (1920 x 1080 at 125 %).
#   python3 states.py <folder of pictures> [step, such as 01-start]
# Limits: 4.5 for a text, 3 for a sign. Then one line per state: whether a
# shade or a patch can be seen where the text would read without it.
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from measure import *
import signs
SEEN = 1.1  # what is beside the letters against what is 10 to 14 px off them
def box(x, y, w, h): return (x, y, x + w, y + h)
RIGHT = {'dock Ethernet': (1514, 1006, 1579, 1027), 'dock clock': (1615, 1004, 1704, 1028), 'dock SAT': (1733, 1002, 1762, 1016), 'dock DEC 26': (1721, 1017, 1775, 1031)}
MOON = {'dock Ethernet': (1500, 1006, 1565, 1027), 'dock clock': (1601, 1004, 1690, 1028), 'dock SAT': (1726, 1002, 1755, 1016), 'dock DEC 26': (1707, 1017, 1760, 1031)}
SONG = {'Island song': (904, 28, 1008, 51), 'Island artist': (904, 52, 990, 69)}
NIGHT = {'date': (1479, 55, 1639, 76), 'clock': (1479, 82, 1636, 148), 'PM': (1636, 129, 1665, 147), 'city': (1671, 109, 1761, 130), 'Weather': (1504, 280, 1564, 299), 'line': (1479, 310, 1700, 330), 'button': (1494, 410, 1558, 431)}
CHILL = {'song': (1609, 56, 1748, 80), 'artist': (1609, 82, 1702, 100), 'left': (1609, 127, 1640, 144), 'whole': (1820, 127, 1872, 144), 'Weather': (1504, 280, 1564, 299), 'line': (1479, 310, 1700, 330), 'button': (1494, 410, 1558, 431)}
FOCUS = {'Focus': (1504, 55, 1549, 74), '24:43': (1504, 129, 1567, 150), 'of 25 min': (1504, 154, 1569, 171), 'Round': (1609, 93, 1747, 116), 'Break at': (1609, 117, 1727, 136), 'Pause': (1650, 178, 1704, 199),
         'Next event': (1504, 280, 1581, 299), 'line 1': (1479, 316, 1824, 337), 'line 2': (1479, 338, 1696, 359), 'button': (1522, 410, 1674, 432)}
SONG_TILE = {'dock song': (981, 997, 1071, 1014), 'dock artist': (981, 1017, 1072, 1034)}
STATES = [('night-light', 'dark', {**NIGHT, 'dock city': (1104, 1006, 1179, 1027), **MOON, 'Island bars*': (930, 38, 971, 57), 'Island bell*': (1011, 37, 1032, 59)}),
          ('night-auto', 'light', {**NIGHT, 'dock city': (1111, 1006, 1186, 1027), **RIGHT, **SONG}),
          ('chill-dark', 'light', {**CHILL, 'dock city': (1181, 1006, 1257, 1027), **RIGHT, **SONG_TILE, **SONG}),
          ('chill-auto', 'dark', {**CHILL, 'dock city': (1181, 1006, 1257, 1027), **RIGHT, **SONG_TILE, **SONG}),
          ('focus-dark', 'light', {**FOCUS, 'dock 24:44': (998, 1005, 1056, 1028), 'dock calendar': (1129, 1006, 1239, 1027), **RIGHT, 'Island timer': (1019, 39, 1066, 58)}),
          ('focus-auto', 'dark', {**FOCUS, 'dock 24:43': (998, 1005, 1056, 1028), 'dock calendar': (1129, 1006, 1239, 1027), **RIGHT, 'Island timer': (897, 39, 944, 58)})]
# These buttons are filled, their ink is the other one there.
OTHER = {('night-light', 'button'), ('night-auto', 'button'), ('chill-dark', 'button'), ('focus-dark', 'button'), ('focus-auto', 'button')}
def shade(path, b, ink):
    pad = 16; a = np.asarray(Image.open(path).convert('RGB').crop((b[0]-pad, b[1]-pad, b[2]+pad, b[3]+pad))).astype(float); y = L(a)
    mine = y[pad:-pad, pad:-pad]; k = np.quantile(mine, .98 if ink == 'light' else .02); m0 = np.median(mine); g = np.sqrt
    core = np.zeros(y.shape, bool); core[pad:-pad, pad:-pad] = np.abs(g(mine) - g(k)) < .72 * abs(g(m0) - g(k))
    # Other letters nearby aren't the background.
    like = grow(np.abs(g(y) - g(k)) < .4 * abs(g(m0) - g(k)), 3)
    near = y[grow(core, 4) & ~grow(core, 2)]; off = y[grow(core, 14) & ~grow(core, 10) & ~like]
    if off.size < 40: return None
    return float(cr(np.median(near), np.median(off))), float(np.quantile(cr(off, k), .25))
if __name__ == '__main__':
    where, step = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else '01-start'
    shapes = [(n, signs.shape(signs.lum(f'{where}/{f}.jpg'), b), b, far) for n, f, b, far in signs.SIGNS] if os.path.exists(f'{where}/{signs.SIGNS[0][1]}.jpg') else []
    last = []
    for name, ink, boxes in STATES:
        path = f'{where}/{name}-{step}.jpg'
        if not os.path.exists(path): print(f'{name}: NO PICTURE, so NOT JUDGED'); continue
        print(f'{name}-{step}'); red, needless = [], []
        for n, b in boxes.items():
            filled = (name, n) in OTHER or n in ('button', 'Pause'); i = ({'light': 'dark', 'dark': 'light'}[ink] if (name, n) in OTHER else ink); limit = 3 if n.endswith('*') else 4.5
            try: r = measure(path, b, i)
            except ValueError: print(f'  {n:14} NOT JUDGED: no letters found'); red.append(n); continue
            help = shade(path, b, i)
            bad = r['worst'] < limit
            if bad: red.append(n)
            if help and help[0] > SEEN and help[1] >= limit and not filled: needless.append(n)
            print(f"  {n:14} {r['worst']:5}{' red' if bad else '    '}  " + (f"on what is 10 to 14 px off {help[1]:5.2f}, beside the letters against that {help[0]:.2f}" if help else 'nothing free nearby to compare'))
        y = signs.lum(path); found = {n: signs.find(y, s, b, far) for n, s, b, far in shapes}
        for n, s, b, far in shapes:
            at = found[n] if n != 'search' or abs(found[n][0]) > .55 else (np.copysign(1, found['arrow'][0]), 0, 0)
            r = signs.judge(y, s, b, at); bad = r[0] < (4.5 if n == 'language' else 3) or (n != 'language' and r[1] > 1.3)
            if bad: red.append(n)
            print(f"  dock {n:9} {r[0]:5.2f}{' red' if bad else '    '}" + ('' if n == 'language' else f'  behind {r[1]:.2f}'))
        if not shapes: print(f'  the signs: NOT JUDGED, {signs.SIGNS[0][1]} is not in the folder'); red.append('signs')
        last.append(f"{name}: {len(red)} red of {len(boxes) + len(shapes)}; a shade or patch may be seen where it reads without, look at: {', '.join(needless) or 'none'}")
    print('\n' + '\n'.join(last))
