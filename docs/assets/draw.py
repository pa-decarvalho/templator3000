"""templator3000's pixel art, drawn pixel by pixel (#46): the robot, the sun, the favicon, the sticker, the banner.

Redraw them with `python3 docs/assets/draw.py` (needs Pillow, checked with 12; an older one may blur the
small sizes of favicon.ico); each image is written next to this file.
"""
import math
import random
from pathlib import Path

from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parent

C = {
    "k": "#14141c", "a": "#eef1f6", "s": "#c9ced6", "d": "#8a90a0", "n": "#2a2f3d", "w": "#f6f3ea",
    "t": "#22d3c5", "g": "#a8fff6", "o": "#ff7a1a", "p": "#c8520a", "y": "#ffd23f", "h": "#fff3a8",
    "m": "#ff3d8b", "q": "#b8206a", "e": "#5a6072", "v": "#2b1055", "r": "#ff3b3b",
}
RGB = {k: tuple(int(v[i:i + 2], 16) for i in (1, 3, 5)) + (255,) for k, v in C.items()}


def from_rows(rows):
    img = Image.new("RGBA", (len(rows[0]), len(rows)), (0, 0, 0, 0))
    for y, row in enumerate(rows):
        for x, ch in enumerate(row):
            if ch != ".":
                img.putpixel((x, y), RGB[ch])
    return img


def outline(img):
    """A 1px near-black outline around every opaque area."""
    out = img.copy()
    w, h = img.size
    for y in range(h):
        for x in range(w):
            if img.getpixel((x, y))[3]:
                continue
            if any(0 <= x + dx < w and 0 <= y + dy < h and img.getpixel((x + dx, y + dy))[3]
                   for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                out.putpixel((x, y), RGB["k"])
    return out


def save(img, name, scale):
    """Scaled up without smoothing, so that each pixel stays square."""
    img.resize((img.width * scale, img.height * scale), Image.NEAREST).save(OUT / f"{name}.png")


# The robot: drawn as a left half, mirrored; light from the left (the right edge darker).
HALF = [
    "..............kk", ".............kyh", ".............kyy", "..............kk",
    "...............k", "...............k", "........kkkkkkkk", ".......kaaaaaaaa",
    ".......kasssssss", ".......kaskkkkkk", ".......kasknnnnn", ".......kasknntgn",
    "......okasknnttn", "......okasknnnnn", ".......kasknnwkw", ".......kasknnnnn",
    ".......kaskkkkkk", ".......kdsssssss", ".......kdddddddd", "........kkkkkkkk",
    ".............kdd", "......kkkkkkkkkk", "......kaaaaaaaaa", "..kkkkkassssssss",
    ".kdssskasskkkkkk", ".kdssskassknonnt", ".kdssskassknnnnn", ".kdssskassknmmmm",
    ".kdssskasskkkkkk", ".kpookkassssssss", "..kkk.kddddddddd", "......kkkkkkkkkk",
]
SHADE = {"a": "d", "h": "y"}
robot = from_rows([h + "".join(SHADE.get(c, c) for c in reversed(h)) for h in HALF])
save(robot, "robot", 8)


def sun_disk(size, cx, cy, r, horizon, stripes):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    for y in range(horizon):
        for x in range(size):
            if (x - cx) ** 2 + (y - cy) ** 2 <= r * r and y not in stripes:
                f = (y - (cy - r)) / (horizon - (cy - r))
                img.putpixel((x, y), RGB["h" if f < 0.12 else "y" if f < 0.38 else "o" if f < 0.66 else "m"])
    return img


# The emblem: the sun on a neon grid.
emblem = sun_disk(32, 15.5, 15, 11.5, 20, {15, 18})
for x in range(3, 29):
    emblem.putpixel((x, 20), RGB["t"])
for y in range(21, 31):
    half = 9 + (y - 21) * 0.62
    for x in range(32):
        if abs(x - 15.5) <= half:
            f = (y - 20) / 10
            row = (y - 20) in (3, 6, 10)
            col = any(abs(x - (15.5 + k * 9 * f)) < 0.5 for k in range(-2, 3))
            emblem.putpixel((x, y), RGB["m" if row else "q" if col else "v"])
emblem = outline(emblem)
save(emblem, "sun", 8)

# The favicon: the sun alone.
fav = outline(sun_disk(16, 7.5, 8.5, 6.6, 15, {10, 12}))
save(fav, "favicon", 8)
# Each size scaled with NEAREST: left to Pillow, the smaller ones come out blurred.
fav.resize((64, 64), Image.NEAREST).save(OUT / "favicon.ico", sizes=[(16, 16), (32, 32), (64, 64)],
                                         append_images=[fav, fav.resize((32, 32), Image.NEAREST)])


def starburst(size, points=14, outer=None, inner=None, tilt=-10):
    outer, inner = outer or size / 2 - 1.5, inner or size / 2 - 5
    c = (size - 1) / 2
    poly = []
    for i in range(points * 2):
        r = outer if i % 2 == 0 else inner
        a = math.radians(tilt) + math.pi * i / points - math.pi / 2
        poly.append((c + r * math.cos(a), c + r * math.sin(a)))
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    ImageDraw.Draw(img).polygon(poly, fill=RGB["y"])
    for y in range(size):  # a lighter top-left
        for x in range(size):
            if img.getpixel((x, y))[3] and (x - c) + (y - c) < -size * 0.32:
                img.putpixel((x, y), RGB["h"])
    return img


# The sticker: a starburst with a lightning bolt.
star = starburst(32)
bolt = [(17, 7), (11, 17), (15, 17), (13, 25), (21, 13), (17, 13), (19, 7)]
d = ImageDraw.Draw(star)
d.polygon(bolt, fill=RGB["m"])
d.line([(18, 8), (13, 16)], fill=RGB["h"])
star = outline(star)
for p in ((24, 9), (25, 10), (26, 9), (25, 8)):
    star.putpixel(p, RGB["w"])
save(star, "sticker", 8)

# A 5x7 pixel font, the letters the banner needs.
FONT = {
    "T": ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
    "E": ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
    "M": ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
    "P": ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
    "L": ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
    "A": [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "O": [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "R": ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
    "3": ["####.", "....#", "....#", ".###.", "....#", "....#", "####."],
    "0": [".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."],  # slashed
    "S": [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
    "I": ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "#####"],
    "N": ["#...#", "##..#", "#.#.#", "#.#.#", "#..##", "#...#", "#...#"],
    "C": [".####", "#....", "#....", "#....", "#....", "#....", ".####"],
    "H": ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "Y": ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
    "W": ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "##.##", "#...#"],
    "U": ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "B": ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
    "G": [".####", "#....", "#....", "#.###", "#...#", "#...#", ".###."],
    "!": ["..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#.."],
    " ": ["....."] * 7,
}


def text(img, x0, y0, s, scale, colors, shadow=True):
    """colors: one color per glyph row (7), from top to bottom."""
    for layer in ((1, "k"), (0, None)) if shadow else ((0, None),):
        off, fixed = layer
        x = x0
        for ch in s:
            for gy, row in enumerate(FONT[ch]):
                for gx, bit in enumerate(row):
                    if bit == "#":
                        col = RGB[fixed or colors[gy]]
                        for dy in range(scale):
                            for dx in range(scale):
                                img.putpixel((x + gx * scale + dx + off, y0 + gy * scale + dy + off), col)
            x += 6 * scale
    return x


# The banner: 320x80, shown at x4 (1280x320).
W, H, HZ = 320, 80, 52
banner = Image.new("RGBA", (W, H), RGB["k"])
sky = [(11, 6, 32), (27, 12, 60), (43, 16, 85), (70, 22, 105), (90, 26, 110)]
bayer = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]
for y in range(HZ):
    f = y / HZ * (len(sky) - 1)
    i, frac = int(f), f - int(f)
    for x in range(W):
        band = sky[min(i + (frac * 16 > bayer[y % 4][x % 4]), len(sky) - 1)]
        banner.putpixel((x, y), band + (255,))
rnd = random.Random(3000)
for _ in range(70):
    x, y = rnd.randrange(W), rnd.randrange(HZ - 8)
    banner.putpixel((x, y), RGB["w" if rnd.random() < 0.6 else "s"])
for x, y in ((180, 8), (300, 40), (205, 30), (192, 44)):
    for dx, dy in ((0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)):
        banner.putpixel((x + dx, y + dy), RGB["w"])
sun = sun_disk(64, 31.5, 31.5, 24, 48, {37, 40, 43, 46})
banner.alpha_composite(sun, (220, HZ - 48))
for x in range(W):
    banner.putpixel((x, HZ), RGB["t"])
for y in range(HZ + 1, H):
    for x in range(W):
        banner.putpixel((x, y), (11, 6, 20, 255))
d = ImageDraw.Draw(banner)
for k in range(-9, 10):  # from 3px under the horizon, where the lines no longer blur together
    t = 3 / (H + 6 - HZ)
    d.line([(160 + k * 48 * t, HZ + 3), (160 + k * 48, H + 6)], fill=RGB["q"])
for off in (3, 8, 15, 25):
    d.line([(0, HZ + off), (W, HZ + off)], fill=RGB["m"])
banner.alpha_composite(robot, (12, HZ - 31))
chrome = ["a", "a", "s", "d", "s", "a", "w"]
hot = ["h", "y", "y", "o", "o", "m", "m"]
text(banner, 56, 4, "TEMPLATOR", 2, chrome)
text(banner, 56, 21, "3000", 3, hot)
text(banner, 56, 43, "NOW WITH TURBO MERGE!", 1, ["h", "y", "y", "y", "o", "o", "o"])
banner.alpha_composite(star, (284, 4))
banner.resize((1280, 320), Image.NEAREST).save(OUT / "banner.png")
