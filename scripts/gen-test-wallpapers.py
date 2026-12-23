"""Makes the test wallpapers: plain gradients that stand in for the owner's
pack, which never goes in this public repository (docs/wallpapers.md).

Writes src-tauri/wallpapers/ (the eight the installer carries, and a small
picture of every one for the list) and the list crates/core/src/wallpapers/library.json.
With a folder as argument, the rest go there at full size, as the files a
test release would hold.

Run: python3 scripts/gen-test-wallpapers.py [folder]   (needs Pillow)
"""

import hashlib
import io
import json
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SHIPPED = ROOT / "src-tauri/wallpapers"
LIST = ROOT / "crates/core/src/wallpapers/library.json"
SIZE = (1920, 1200)
SMALL = (480, 300)

# A set's pictures, its own first: the colour top left, the one bottom right.
SETS = {
    "desktop": [("#DCE8E0", "#F0CDBE"), ("#1C2430", "#3D4A63")],
    "focus": [("#DDE6DA", "#9DB59B"), ("#EDEBDD", "#B9C7B0")],
    "game": [("#1A0E10", "#8E2430"), ("#120F1C", "#5A2A6B")],
    "stream": [("#10170E", "#6E9A2B"), ("#0E1518", "#2B7F8A")],
    "chill": [("#F6E3D0", "#E3A277"), ("#F3E6E6", "#D9A7A0")],
    "night": [("#0B0D14", "#6B4A1E"), ("#090B12", "#26304F")],
    "code": [("#0D1220", "#35509A"), ("#11101C", "#5B3F94")],
    "create": [("#F7DFE3", "#E08CA5"), ("#EFE2F3", "#A98BD0")],
    "abstract": [("#D9E3F2", "#7E9BCB"), ("#1D1626", "#A04A7A")],
    "minimal": [("#E9E6DF", "#E9E6DF"), ("#23262B", "#23262B")],
}


def rgb(colour):
    return tuple(int(colour[i : i + 2], 16) for i in (1, 3, 5))


def picture(start, end):
    """A gradient from corner to corner: bands of a small one, made big."""
    small = Image.new("RGB", (64, 40))
    for y in range(40):
        for x in range(64):
            along = (x / 63 + y / 39) / 2
            small.putpixel(
                (x, y),
                tuple(round(a + (b - a) * along) for a, b in zip(rgb(start), rgb(end))),
            )
    return small.resize(SIZE, Image.Resampling.BICUBIC)


def jpeg(image):
    out = io.BytesIO()
    image.save(out, "JPEG", quality=88, optimize=True)
    return out.getvalue()


def luminance(colour):
    return sum(w * c for w, c in zip((0.2126, 0.7152, 0.0722), rgb(colour))) / 255


(SHIPPED / "small").mkdir(parents=True, exist_ok=True)
rest = Path(sys.argv[1]) if len(sys.argv) > 1 else None
if rest:
    rest.mkdir(parents=True, exist_ok=True)
rows = []
for name, pair in SETS.items():
    for number, (start, end) in enumerate(pair, 1):
        wallpaper = f"test-{name}-{number}"
        image = picture(start, end)
        data = jpeg(image)
        row = {
            "id": wallpaper,
            "name": f"{name.capitalize()} test {number}",
            "set": name,
            "dark": luminance(start) + luminance(end) < 0.9,
            "file": f"{wallpaper}.jpg",
            "bytes": len(data),
            "sha256": hashlib.sha256(data).hexdigest(),
        }
        if number == 1 and name not in ("abstract", "minimal"):
            row["shipped"] = True
            (SHIPPED / row["file"]).write_bytes(data)
        elif rest:
            (rest / row["file"]).write_bytes(data)
        (SHIPPED / "small" / f"{wallpaper}.jpg").write_bytes(
            jpeg(image.resize(SMALL, Image.Resampling.LANCZOS))
        )
        rows.append(row)
lines = ",\n".join("    " + json.dumps(row) for row in rows)
LIST.write_text(f'{{\n  "release": "wallpapers-test",\n  "wallpapers": [\n{lines}\n  ]\n}}\n')
