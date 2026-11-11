"""Turns raw captures into manual images: crops panel, dialog and menu shots to what changed
against the clean layout (`base.png`), crops tool shots to the options bar and toolbar, and saves
everything as compact JPEG/PNG under the manual's image folder."""
import sys
from pathlib import Path

from PIL import Image, ImageChops

shots = Path(sys.argv[1])
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
base = Image.open(shots / "base.png").convert("RGB")


def save(im, name, width=None):
    if width and im.width > width:
        im = im.resize((width, round(im.height * width / im.width)), Image.LANCZOS)
    im.save(out / f"{name}.jpg", quality=86, optimize=True)


def changed_box(im, before, pad=10):
    diff = ImageChops.difference(im, before).convert("L").point(lambda v: 255 if v > 18 else 0)
    box = diff.getbbox()
    if not box:
        return None
    x0, y0, x1, y1 = box
    return (max(0, x0 - pad), max(0, y0 - pad), min(im.width, x1 + pad), min(im.height, y1 + pad))


for path in sorted(shots.glob("*.png")):
    name = path.stem
    if name == "base" or name.startswith("pre-"):
        continue
    im = Image.open(path).convert("RGB")
    if name.startswith("tool-"):
        # The options bar across the top and the toolbar down the left, side by side.
        bar = im.crop((0, 40, min(im.width, 1100), 78))
        save(bar, name)
        continue
    if name.startswith(("panel-", "dialog-", "menu-")):
        pre = shots / f"pre-{name}.png"
        before = Image.open(pre).convert("RGB") if pre.exists() else base
        box = changed_box(im, before)
        # A change that covers most of the window (a full-window dialog) keeps the whole shot.
        if box and (box[2] - box[0]) * (box[3] - box[1]) < 0.85 * im.width * im.height:
            save(im.crop(box), name, 900)
        else:
            save(im, name, 1200)
        continue
    save(im, name, 1200)
print(f"{len(list(out.glob('*.jpg')))} images in {out}")
