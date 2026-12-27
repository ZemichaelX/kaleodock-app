# Prototype, needs numpy and Pillow: the widgets' small texts where the tone
# is picked by hand (KD-484). python3 widgets.py <folder of pictures>
# Boxes set by hand on the pictures of run 52002108797, 1920 x 1080.
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from measure import measure
FOUR = {'song': (1479, 159, 1583, 180), 'artist': (1479, 180, 1571, 198), 'Focus': (1729, 56, 1774, 74), 'of 25 min': (1757, 154, 1818, 171),
        'date': (1479, 281, 1555, 299), 'city': (1479, 356, 1568, 376), 'Memory': (1729, 281, 1790, 299), 'in use': (1704, 420, 1842, 438)}
SONG_M = {'song': (1609, 56, 1748, 80), 'artist': (1609, 82, 1711, 100), 'left': (1609, 127, 1640, 144), 'whole': (1820, 127, 1872, 144)}
FOCUS_M = {'Focus': (1504, 281, 1549, 299), 'of 25 min': (1504, 379, 1569, 396), 'Break at': (1609, 343, 1727, 361)}
T = [('night-light-01-start', 'dark', {'date': (1479, 55, 1639, 76), 'city': (1671, 109, 1761, 130), 'Weather': (1504, 280, 1564, 299), 'line': (1479, 310, 1700, 330)}),
     ('code-light-01-start', 'dark', {'CPU': (1504, 55, 1538, 74), 'Memory': (1669, 91, 1730, 110), 'GPU': (1669, 134, 1703, 152), 'Top app': (1669, 177, 1727, 197), 'date': (1479, 280, 1638, 300), 'city': (1671, 334, 1761, 354)}),
     ('focus-dark-01-start', 'light', {'Focus': (1504, 55, 1549, 74), 'of 25 min': (1504, 154, 1569, 171), 'Break at': (1609, 117, 1727, 136), 'Next event': (1504, 280, 1581, 299), 'line 1': (1479, 316, 1824, 337), 'line 2': (1479, 338, 1696, 359)}),
     ('chill-dark-01-start', 'light', {**SONG_M, 'Weather': (1504, 280, 1564, 299), 'line': (1479, 310, 1700, 330)}),
     ('create-dark-01-start', 'light', {**SONG_M, **FOCUS_M}),
     ('desktop-dark-10-wallpaper-changed', 'light', FOUR),
     ('desktop-light-10-wallpaper-changed', 'dark', FOUR),
     ('create-light-10-wallpaper-changed', 'dark', {**SONG_M, **FOCUS_M}),
     # Tone and wallpaper agree: these should come out green.
     ('desktop-light-01-start', 'dark', FOUR), ('desktop-dark-01-start', 'light', FOUR), ('create-light-01-start', 'dark', {**SONG_M, **FOCUS_M})]
for f, ink, boxes in T:
    print(f)
    for n, b in boxes.items():
        r = measure(f'{sys.argv[1]}/{f}.jpg', b, ink)
        print(f"  {n:10} middle {r['middle']:5} worst {r['worst']:5}  {'red' if r['worst'] < 4.5 else ''}")
