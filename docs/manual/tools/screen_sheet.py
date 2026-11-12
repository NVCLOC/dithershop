"""Builds the manual's Dither Studio screen sheet: every screen on the same image, labelled.

Usage: python screen_sheet.py <dithershop-cli> <source image> <output .jpg>

Renders each screen with the CLI (filter.ditherStudio, one paletteDither stage with the
"Ice Blue" palette) on a small crop of the source, then lays them out by family.
"""
import json
import os
import subprocess
import sys
import tempfile

from PIL import Image, ImageDraw, ImageFont

CELL_W, CELL_H, LABEL = 240, 160, 22
COLS = 6
PALETTE = ["#05070c", "#1b2f4d", "#9cc6ef", "#c8d8f0", "#ffffff"]


def run(cli, *args):
    out = subprocess.run([cli, *args], capture_output=True, text=True, encoding="utf-8")
    if out.returncode != 0:
        raise RuntimeError(out.stderr.strip() or out.stdout.strip())
    return out.stdout


def catalogue(cli, src):
    out = run(cli, "run", src, "--cmd", "filter.filterGallery", "--params", '{"list":true}')
    for line in out.splitlines():
        line = line.strip()
        if line.startswith("{"):
            r = json.loads(line).get("result") or {}
            if "ditherScreens" in r:
                return r["ditherScreens"]
    raise RuntimeError("no screen catalogue in the CLI output")


def main(cli, src, dest):
    work = tempfile.mkdtemp(prefix="screens-")
    small = os.path.join(work, "source.png")
    im = Image.open(src).convert("RGB")
    # The wave's crest: the most detail in a small frame.
    w, h = im.size
    crop = im.crop((int(w * 0.16), int(h * 0.08), int(w * 0.16) + int(w * 0.42), int(h * 0.08) + int(w * 0.28)))
    crop.resize((CELL_W, CELL_H), Image.LANCZOS).save(small)
    screens = catalogue(cli, small)
    families = []
    for s in screens:
        if s["family"] not in families:
            families.append(s["family"])
    tiles = []
    for fam in families:
        for s in [s for s in screens if s["family"] == fam]:
            out = os.path.join(work, f"{s['key']}.png")
            stage = {"filter": "paletteDither", "visible": True, "params": {"algorithm": s["key"], "cellSize": 2, "colorDepth": 5, "contrast": 120, "palette": PALETTE}}
            run(cli, "run", small, "--cmd", "filter.ditherStudio", "--params", json.dumps({"effects": [stage]}), "--out", out)
            tiles.append((fam, s["name"], Image.open(out).convert("RGB")))
    try:
        font = ImageFont.truetype("segoeui.ttf", 14)
        head = ImageFont.truetype("segoeuib.ttf", 18)
    except OSError:
        font = head = ImageFont.load_default()
    rows = []
    for fam in families:
        items = [t for t in tiles if t[0] == fam]
        rows.append(("head", fam, len(items)))
        for i in range(0, len(items), COLS):
            rows.append(("tiles", items[i:i + COLS], 0))
    height = sum(34 if r[0] == "head" else CELL_H + LABEL + 8 for r in rows) + 10
    sheet = Image.new("RGB", (COLS * (CELL_W + 8) + 8, height), (22, 24, 30))
    d = ImageDraw.Draw(sheet)
    y = 6
    for kind, data, count in rows:
        if kind == "head":
            d.text((8, y + 6), f"{data} ({count})", font=head, fill=(235, 238, 245))
            y += 34
            continue
        for i, (_, name, tile) in enumerate(data):
            x = 8 + i * (CELL_W + 8)
            sheet.paste(tile, (x, y))
            d.text((x + 2, y + CELL_H + 3), name, font=font, fill=(200, 205, 215))
        y += CELL_H + LABEL + 8
    sheet.save(dest, quality=86)
    print(f"{len(tiles)} screens -> {dest}")


if __name__ == "__main__":
    main(*sys.argv[1:4])
