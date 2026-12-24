"""Rehearsal only: a made-up wallpaper pack under the owner's file names.

python3 rehearsal/pack.py <folder>: the pictures and wallpapers-small.zip
there, and lists/manifest.json and lists/small.json that fit them.
"""
import hashlib
import io
import json
import sys
import zipfile
from pathlib import Path

from PIL import Image

out = Path(sys.argv[1])
(out / "lists").mkdir(parents=True, exist_ok=True)
lists = Path("scripts/release/wallpapers")
manifest = json.loads((lists / "manifest.json").read_text())
small = json.loads((lists / "small.json").read_text())


def picture(name, size):
    seed = hashlib.sha256(name.encode()).digest()
    dot = Image.new("RGB", (2, 2))
    dot.putdata([tuple(seed[i : i + 3]) for i in (0, 3, 6, 9)])
    data = io.BytesIO()
    dot.resize(size, Image.Resampling.BICUBIC).save(data, "JPEG", quality=60)
    return data.getvalue()


def entry(one, data):
    one["bytes"], one["sha256"] = len(data), hashlib.sha256(data).hexdigest()


for wallpaper in manifest["wallpapers"]:
    for variant in wallpaper["variants"].values():
        data = picture(variant["jpg"]["file"], (variant["width"], variant["height"]))
        (out / variant["jpg"]["file"]).write_bytes(data)
        entry(variant["jpg"], data)
with zipfile.ZipFile(out / small["zip"]["file"], "w", zipfile.ZIP_DEFLATED) as pack:
    for one in small["files"]:
        data = picture(one["file"], (small["width"], small["height"]))
        pack.writestr(one["file"], data)
        entry(one, data)
entry(small["zip"], (out / small["zip"]["file"]).read_bytes())
(out / "lists/manifest.json").write_text(json.dumps(manifest, indent=1))
(out / "lists/small.json").write_text(json.dumps(small, indent=1))
print(len(list(out.glob("*.jpg"))), "made-up pictures")
