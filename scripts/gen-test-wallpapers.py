"""Makes the test wallpapers: plain gradients that stand in for the owner's
pack, which never goes in this public repository (docs/wallpapers.md).

Only the tests use them: a build without the pack has no wallpapers. Writes
crates/core/src/wallpapers/test/: the eight an installer carries, a small
picture of every one, and library.json in the form of the owner's own list
(branch design-handoff-wallpapers).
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
SHIPPED = ROOT / "crates/core/src/wallpapers/test"
LIST = SHIPPED / "library.json"
SHAPES = {"16:9": (1920, 1080), "21:9": (1920, 823)}
SMALL = (480, 270)
SCENES = ["desktop", "focus", "game", "stream", "chill", "night", "code", "create"]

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


def picture(start, end, size):
    """A gradient from corner to corner: bands of a small one, made big."""
    small = Image.new("RGB", (64, 40))
    for y in range(40):
        for x in range(64):
            along = (x / 63 + y / 39) / 2
            small.putpixel(
                (x, y),
                tuple(round(a + (b - a) * along) for a, b in zip(rgb(start), rgb(end))),
            )
    return small.resize(size, Image.Resampling.BICUBIC)


def jpeg(image):
    out = io.BytesIO()
    image.save(out, "JPEG", quality=88, optimize=True)
    return out.getvalue()


def listed(name, data):
    return {"file": name, "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def luminance(colour):
    return sum(w * c for w, c in zip((0.2126, 0.7152, 0.0722), rgb(colour))) / 255


(SHIPPED / "small").mkdir(parents=True, exist_ok=True)
rest = Path(sys.argv[1]) if len(sys.argv) > 1 else None
if rest:
    rest.mkdir(parents=True, exist_ok=True)
sets, wallpapers = [], []
for name, pair in SETS.items():
    ids = []
    for number, (start, end) in enumerate(pair, 1):
        variants = {}
        for shape, size in SHAPES.items():
            stem = f"{name}-{number:02}-test-{number}-{size[0]}x{size[1]}"
            data = jpeg(picture(start, end, size))
            # The app never reads the AVIF: the list only has to have one.
            avif = b"not a picture: " + stem.encode()
            variants[shape] = {
                "width": size[0],
                "height": size[1],
                "focal": [0.5, 0.5],
                "avif": listed(f"{stem}.avif", avif),
                "jpg": listed(f"{stem}.jpg", data),
            }
            if number == 1 and name in SCENES and shape == "16:9":
                (SHIPPED / f"{stem}.jpg").write_bytes(data)
            elif rest:
                (rest / f"{stem}.jpg").write_bytes(data)
        (SHIPPED / "small" / f"{name}-test-{number}.jpg").write_bytes(
            jpeg(picture(start, end, SMALL))
        )
        ids.append(f"{name}/test-{number}")
        wallpapers.append(
            {
                "id": ids[-1],
                "name": f"{name.capitalize()} test {number}",
                "set": name,
                "setName": name.capitalize(),
                "number": f"{number:02}",
                **({"scene": name} if name in SCENES else {}),
                "tone": "dark" if luminance(start) + luminance(end) < 0.9 else "light",
                "upscaled": False,
                "variants": variants,
            }
        )
    scene = name if name in SCENES else None
    sets.append({"id": name, "name": name.capitalize(), "scene": scene, "ids": ids})
defaults = {"desktop": {"light": "desktop/test-1", "dark": "desktop/test-2"}}
defaults |= {scene: f"{scene}/test-1" for scene in SCENES[1:]}
document = {
    "version": 1,
    "revision": 0,
    "count": len(wallpapers),
    "defaults": defaults,
    "sets": sets,
    "wallpapers": wallpapers,
}
LIST.write_text(json.dumps(document, indent=1) + "\n")
