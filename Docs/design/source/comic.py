"""Prints the "comic" treatment from two of worlds.py's renders (flat and shade): the shade becomes
dots of ink, and lines burst from the blow. python comic.py <render folder>  (Pillow, numpy)"""
import math, random, sys
import numpy as np
from PIL import Image, ImageDraw

d = sys.argv[1]
flat = np.asarray(Image.open(f"{d}/layer-flat.jpg").convert("RGB")).astype(float)
rgb = np.asarray(Image.open(f"{d}/layer-shade.jpg").convert("RGB")).astype(float) / 255
shade = rgb.mean(axis=2)
shade[rgb[..., 2] - rgb[..., 0] > .35] = 1  # the sky
h, w = shade.shape
y, x = np.mgrid[0:h, 0:w]
a, step = math.radians(35), 9
u, v = (x * math.cos(a) + y * math.sin(a)) / step % 1 - .5, (-x * math.sin(a) + y * math.cos(a)) / step % 1 - .5
# A darker shade is a bigger dot; the lit band has none, and neither has the ink itself.
size = np.where(shade > .93, 0, np.where(shade > .74, .24, np.where(shade > .45, .4, 0)))
dots = np.hypot(u, v) < size
flat[dots] = flat[dots] * .35 + np.array([22, 26, 43]) * .65
im = Image.fromarray(flat.astype("uint8")); pen = ImageDraw.Draw(im)
q, cx, cy = random.Random(4), w * .47, h * .42
for k in range(110):
    t = k * math.tau / 110 + q.uniform(-.02, .02); r = q.uniform(.40, .52) * w; b = q.uniform(.002, .009)
    pen.polygon([(cx + r * math.cos(t), cy + r * .72 * math.sin(t)), (cx + 2 * w * math.cos(t - b), cy + 2 * w * math.sin(t - b)), (cx + 2 * w * math.cos(t + b), cy + 2 * w * math.sin(t + b))], fill=(22, 26, 43))
im.save(f"{d}/t_ink.jpg", quality=90)
