"""Builds the README example posters by driving a private Dithershop instance over its control
channel: a photo per poster, cut-out elements (flares, clouds, globes, bubbles, birds, balloons),
and titles set in Orbitron (OFL) placed as images. Saves each poster's .pcraft and PNG.

usage:
    python -I make_posters.py <path to the Dithershop app> [poster ...]         --photos <folder with the photos> --elements <folder with <kind>/<kind>_<n>.png cut-outs>         --font <Orbitron-Variable.ttf> --out <output folder>

The posters name the files they use (pylon-at-night.png, flares/flares_15.png, ...); put your own
by editing the poster functions below.
"""
import argparse
import json
import os
import socket
import subprocess
import sys
import time

from PIL import Image, ImageDraw, ImageFont, ImageFilter

ap = argparse.ArgumentParser(description="Build the example posters with Dithershop.")
ap.add_argument("exe", help="the Dithershop executable")
ap.add_argument("posters", nargs="*", help="poster functions to build (default: all)")
ap.add_argument("--photos", default=os.environ.get("DITHERSHOP_PHOTOS", "photos"), help="folder holding the photos")
ap.add_argument("--elements", default=os.environ.get("DITHERSHOP_ELEMENTS", "elements"), help="folder holding <kind>/<kind>_<n>.png cut-outs")
ap.add_argument("--font", default=os.environ.get("DITHERSHOP_TITLE_FONT", "Orbitron-Variable.ttf"), help="title font file")
ap.add_argument("--out", default=os.environ.get("DITHERSHOP_POSTER_OUT", "poster-output"), help="folder the posters are saved into")
ARGS, _ = ap.parse_known_args()
EXE = ARGS.exe
ONLY = set(ARGS.posters)
PORT = 47891
QA = os.environ.get("DITHERSHOP_QA_DIR", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "posters-run"))
EDITED = os.path.abspath(ARGS.photos)
RES = os.path.abspath(ARGS.elements)
ACTIVE = os.path.abspath(ARGS.out)
OUT = os.path.join(ACTIVE, "posters")
TEXT = os.path.join(OUT, "_titles")
FONT = ARGS.font
W, H = 1080, 1350
os.makedirs(TEXT, exist_ok=True)
os.makedirs(QA, exist_ok=True)


def title_png(name, lines, color, size=118, tracking=6, glow=None, sub=None, sub_size=21):
    """Big tracked Orbitron title (+ small subtitle) on transparency."""
    img = Image.new("RGBA", (W, 520), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    y = 10
    for i, line in enumerate(lines):
        f = ImageFont.truetype(FONT, size)
        try:
            f.set_variation_by_name("Black")
        except Exception:
            pass
        x = 0
        widths = [d.textlength(ch, font=f) for ch in line]
        total = sum(widths) + tracking * (len(line) - 1)
        x = (W - total) / 2
        for ch, wch in zip(line, widths):
            d.text((x, y), ch, font=f, fill=color)
            x += wch + tracking
        y += int(size * 1.02)
    if sub:
        f = ImageFont.truetype(FONT, sub_size)
        try:
            f.set_variation_by_name("Medium")
        except Exception:
            pass
        widths = [d.textlength(ch, font=f) for ch in sub]
        total = sum(widths) + 4 * (len(sub) - 1)
        x = (W - total) / 2
        for ch, wch in zip(sub, widths):
            d.text((x, y + 14), ch, font=f, fill=color)
            x += wch + 4
    bbox = img.getbbox()
    img = img.crop((0, 0, W, bbox[3] + 30))
    if glow:
        halo = Image.new("RGBA", img.size, glow + (0,))
        halo.putalpha(img.getchannel("A").filter(ImageFilter.GaussianBlur(14)))
        img = Image.alpha_composite(halo, img)
    path = os.path.join(TEXT, name + ".png")
    img.save(path)
    return path, img.size


class App:
    def __init__(self):
        cfg = os.path.join(QA, "config-posters")
        token = os.path.join(QA, "token-posters")
        if os.path.exists(token):
            os.remove(token)
        env = dict(os.environ, PHOTOCRAFT_CONFIG_DIR=cfg)
        args = [EXE, "--new-instance", "--control", str(PORT), "--control-token-file", token,
                "--automation-read-root", EDITED, "--automation-read-root", RES,
                "--automation-write-root", ACTIVE]
        self.proc = subprocess.Popen(args, cwd=QA, env=env)
        until = time.time() + 60
        while True:
            if self.proc.poll() is not None:
                raise SystemExit(f"app exited {self.proc.returncode}")
            try:
                self.sock = socket.create_connection(("127.0.0.1", PORT))
                break
            except OSError:
                if time.time() > until:
                    raise
                time.sleep(0.3)
        self.sock.settimeout(900)
        self.f = self.sock.makefile("rw", encoding="utf-8", newline="\n")
        self.n = 0
        self.call("auth", {"token": open(token, encoding="utf-8").read().strip()})
        self.call("ui.resize", {"width": 1500, "height": 1000})

    def call(self, method, params=None):
        self.n += 1
        self.f.write(json.dumps({"id": self.n, "method": method, "params": params or {}}) + "\n")
        self.f.flush()
        r = json.loads(self.f.readline())
        if not r.get("ok"):
            raise RuntimeError(f"{method} {json.dumps(params)[:200]}: {r.get('error')}")
        return r.get("result")

    def run(self, cmd, params=None):
        return self.call("engine.execute", {"command": cmd, "params": params or {}})

    def place(self, path, scale=None, center=None, blend=None, opacity=None, name=None):
        p = {"path": path, "smartObject": False, "fit": False}
        if scale is not None:
            p["scale"] = scale
        if center is not None:
            p["center"] = center
        r = self.call("app.place", p)
        props = {}
        if blend:
            props["blend"] = blend
        if opacity is not None:
            props["opacity"] = opacity
        if name:
            props["name"] = name
        if props:
            self.run("layer.setProps", props)
        return r

    def cover(self, path, cx=None, cy=None, zoom=1.0):
        """Place a photo so it covers the canvas."""
        w, h = Image.open(path).size
        k = max(W / w, H / h) * zoom * 100
        return self.place(path, scale=k, center=[cx if cx is not None else W / 2, cy if cy is not None else H / 2], name="Photo")

    def studio(self, effects):
        fx = [{"filter": f, "params": p, "visible": True} for f, p in effects]
        return self.run("filter.ditherStudio", {"target": "pixels", "ditherStudio": True, "effects": fx})

    def new(self, bg="black"):
        self.run("file.new", {"width": W, "height": H, "background": bg, "resolution": 72})

    def save(self, name):
        self.call("app.save", {"path": f"posters/{name}.pcraft"})
        self.call("app.save", {"path": f"posters/{name}.png"})
        self.call("ui.menu.invoke", {"id": "view.fitOnScreen"})
        time.sleep(0.6)
        self.call("ui.screenshot", {"path": f"posters/_screens/{name}.png"})
        print("saved", name, flush=True)

    def close(self):
        try:
            self.call("app.quit")
        except Exception:
            pass
        try:
            self.proc.wait(20)
        except Exception:
            self.proc.kill()


def res(kind, n):
    return os.path.join(RES, kind, f"{kind}_{n}.png")


def size_of(path):
    return Image.open(path).size


def fit_scale(path, width):
    return width / size_of(path)[0] * 100


BLUES = ["#02030a", "#0a1a6b", "#2f6bff", "#9cc4ff", "#eaf3ff"]
AMBER = ["#070504", "#3b1f0c", "#b8641d", "#ffc56b", "#fff4dc"]
PAPER = ["#1a1712", "#f1e9d8"]


def night_signal(a):
    a.new()
    a.cover(os.path.join(EDITED, "pylon-at-night.png"))
    a.run("image.adjustments.levels", {"inBlack": 0, "gamma": 1.5, "inWhite": 210})
    a.studio([
        ("paletteDither", {"algorithm": "waveVertical", "cellSize": 3, "contrast": 150, "brightness": 6, "colorDepth": 5, "palette": BLUES,
                           "bendAmount": 16, "bendRepeat": 2, "bend": [[0, 0], [0.25, 0.8], [0.5, 0], [0.75, -0.8], [1, 0]]}),
        ("glow", {"threshold": 55, "radius": 30, "strength": 150, "tint": 60, "hue": 220}),
        ("lightOrbs", {"density": 40, "spacing": 70, "size": 6, "glow": 140, "tint": 80, "hue": 215, "seed": 8459}),
    ])
    f = res("flares", 15)
    a.place(f, scale=fit_scale(f, 900), center=[760, 980], blend="Screen", opacity=0.7, name="Lens")
    t, (tw, th) = title_png("night_signal", ["NIGHT", "SIGNAL"], (225, 236, 255, 255), glow=(60, 120, 255), sub="WAVE VERTICAL  /  GLOW  /  LIGHT ORBS")
    a.place(t, center=[W / 2, H - th / 2 - 50], name="Title")
    a.save("night-signal")


def after_hours(a):
    a.new()
    a.cover(os.path.join(EDITED, "foggy-tower.png"), cy=H / 2 + 60)
    a.studio([
        ("paletteDither", {"algorithm": "bayer8", "cellSize": 2, "contrast": 135, "brightness": 4, "colorDepth": 5, "palette": AMBER}),
        ("glow", {"threshold": 55, "radius": 40, "strength": 260, "tint": 70, "hue": 35}),
        ("signalLines", {"spacing": 4, "strength": 22}),
    ])
    c = res("clouds", 26)
    a.place(c, scale=fit_scale(c, 1400), center=[W / 2, H - 120], blend="Screen", opacity=0.55, name="Fog")
    f = res("flares", 14)
    a.place(f, scale=fit_scale(f, 520), center=[640, 545], blend="Screen", opacity=0.9, name="Spire flare")
    t, (tw, th) = title_png("after_hours", ["AFTER", "HOURS"], (255, 236, 200, 255), glow=(255, 140, 40), sub="BAYER 8x8  /  AMBER PALETTE  /  GLOW")
    a.place(t, center=[W / 2, th / 2 + 40], name="Title")
    a.save("after-hours")


def small_world(a):
    a.new("#050b10")
    a.cover(os.path.join(EDITED, "cat-in-grass.png"), cy=H / 2 + 40, zoom=1.05)
    a.run("image.adjustments.levels", {"inBlack": 0, "gamma": 1.4, "inWhite": 200})
    a.studio([
        ("characterScreen", {"cellSize": 8, "useSourceColor": False, "depth": 64, "foreground": "#7dffc0", "background": "#04080c"}),
        ("glow", {"threshold": 45, "radius": 14, "strength": 160, "tint": 30, "hue": 150}),
    ])
    g = res("globes", 14)
    a.place(g, scale=fit_scale(g, 300), center=[830, 230], name="Globe")
    a.studio([("paletteDither", {"algorithm": "atkinson", "cellSize": 2, "colorDepth": 6, "palette": ["#04080c", "#0b3d2e", "#1f8a5b", "#5fd3a0", "#d9fff0", "#2f6bff"]}),
              ("glow", {"threshold": 30, "radius": 24, "strength": 200, "tint": 50, "hue": 160})])
    b = res("bubbles", 28)
    a.place(b, scale=fit_scale(b, 520), center=[250, 330], blend="Screen", opacity=0.85, name="Bubbles")
    b = res("bubbles", 21)
    a.place(b, scale=fit_scale(b, 380), center=[930, 760], blend="Screen", opacity=0.7, name="Bubble trail")
    t, (tw, th) = title_png("small_world", ["SMALL", "WORLD"], (210, 255, 232, 255), glow=(30, 200, 120), sub="CHARACTER SCREEN  /  ATKINSON  /  GLOW")
    a.place(t, center=[W / 2, H - th / 2 - 40], name="Title")
    a.save("small-world")


def migration(a):
    a.new("#f1e9d8")
    a.cover(os.path.join(EDITED, "ducks-on-dock.png"), cx=W / 2 - 330, cy=H / 2 + 60, zoom=1.1)
    a.studio([
        ("paletteDither", {"algorithm": "atkinson", "cellSize": 2, "contrast": 135, "brightness": -12, "colorDepth": 2, "palette": PAPER}),
    ])
    g = res("animals", 13)
    a.place(g, scale=fit_scale(g, 600), center=[660, 470], name="Geese")
    a.studio([("paletteDither", {"algorithm": "floydSteinberg", "cellSize": 2, "colorDepth": 2, "contrast": 140, "palette": PAPER})])
    d = res("animals", 11)
    a.place(d, scale=fit_scale(d, 380), center=[220, 560], name="Doves")
    a.studio([("paletteDither", {"algorithm": "floydSteinberg", "cellSize": 2, "colorDepth": 2, "contrast": 160, "palette": PAPER})])
    t, (tw, th) = title_png("migration", ["MIGRATION"], (241, 233, 216, 255), size=112, sub="ATKINSON  /  FLOYD-STEINBERG  /  TWO-INK PRINT")
    a.place(t, center=[W / 2, th / 2 + 36], name="Title")
    a.save("migration")


def sky_fair(a):
    a.new()
    a.cover(os.path.join(EDITED, "city-skyline.png"), cy=H / 2 + 120, zoom=1.2)
    a.run("image.adjustments.levels", {"inBlack": 10, "gamma": 1.5, "inWhite": 200})
    a.studio([
        ("paletteDither", {"algorithm": "bayer4", "cellSize": 2, "contrast": 120, "colorDepth": 6,
                           "palette": ["#0b0e1a", "#27304f", "#5c6f9c", "#a7b6d6", "#ffd6a0", "#ff7a59"]}),
    ])
    for n, w, cx, cy, op in [(13, 330, 790, 300, 1.0), (6, 420, 300, 470, 1.0), (1, 210, 600, 620, 1.0), (22, 150, 900, 640, 1.0), (12, 120, 160, 210, 1.0)]:
        p = res("balloons", n)
        a.place(p, scale=fit_scale(p, w), center=[cx, cy], name=f"Balloon {n}", opacity=op)
    a.studio([("glow", {"threshold": 50, "radius": 26, "strength": 140, "tint": 20, "hue": 25})])
    c = res("clouds", 10)
    a.place(c, scale=fit_scale(c, 900), center=[W / 2 - 160, 820], blend="Screen", opacity=0.45, name="Cloud")
    t, (tw, th) = title_png("sky_fair", ["SKY FAIR"], (255, 240, 225, 255), size=124, glow=(255, 110, 70), sub="BAYER 4x4  /  PLACED ELEMENTS  /  GLOW")
    a.place(t, center=[W / 2, H - th / 2 - 50], name="Title")
    a.save("sky-fair")


def afterglow(a):
    a.new()
    a.cover(os.path.join(EDITED, "fireworks-over-bay.png"), cx=W / 2 + 40, cy=H / 2 - 100, zoom=1.0)
    a.run("image.adjustments.levels", {"inBlack": 4, "gamma": 1.6, "inWhite": 210})
    a.studio([
        ("paletteDither", {"algorithm": "stipple", "cellSize": 2, "contrast": 150, "colorDepth": 6,
                           "palette": ["#030208", "#1b0b2e", "#6b1d5c", "#ff3d6e", "#ffb347", "#fff2d6"]}),
        ("glow", {"threshold": 35, "radius": 60, "strength": 420, "tint": 40, "hue": 340}),
        ("lightOrbs", {"density": 55, "spacing": 54, "size": 8, "glow": 160, "tint": 70, "hue": 330, "seed": 9082}),
        ("channelSplit", {"distance": 4, "angle": 0, "strength": 70}),
    ])
    f = res("flares", 19)
    a.place(f, scale=fit_scale(f, 520), center=[300, 360], blend="Screen", opacity=0.85, name="Star")
    t, (tw, th) = title_png("afterglow", ["AFTERGLOW"], (255, 228, 236, 255), size=112, glow=(255, 60, 120), sub="STIPPLE  /  GLOW  /  LIGHT ORBS  /  RGB SPLIT")
    a.place(t, center=[W / 2, H - th / 2 - 60], name="Title")
    a.save("afterglow")


POSTERS = [night_signal, after_hours, small_world, migration, sky_fair, afterglow]

if __name__ == "__main__":
    os.makedirs(os.path.join(OUT, "_screens"), exist_ok=True)
    app = App()
    failed = []
    try:
        for poster in POSTERS:
            if ONLY and poster.__name__ not in ONLY:
                continue
            try:
                poster(app)
            except Exception as e:
                failed.append(poster.__name__)
                print("FAILED", poster.__name__, e, flush=True)
            try:
                app.run("file.close", {"save": False})
            except Exception:
                try:
                    app.run("file.closeAll", {})
                except Exception:
                    pass
    finally:
        app.close()
    print("failed:", failed)
