"""The concept renders of the plan: the key picture, the five worlds, the foes, a machine, playing
together, and three ways to draw it. The spider, nutlings and shapes come from scenes.py.

    Blender -b --factory-startup -P worlds.py -- <out folder> [scene ...]
"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from scenes import *

Q = lambda *e: Euler(e).to_quaternion()
FRIEND = dict(body=CORAL, trim="fff4f0", eye="ffb3b8")
YELLOW = dict(body=CRATE, trim=DARK, eye="fff2a8")
VIOLET = dict(body="9b7bff", trim="ffffff", eye="e3d8ff")


def wall_x(x, y0, y1, rows, hole=None, r=2.0):
    """A brick wall across the way, with a ragged hole centred at `hole` (y, z)."""
    n = 0
    for k in range(rows):
        y = y0 - (.6 if k % 2 else 0)
        while y < y1:
            c, z = y + .6, .25 + k * .5
            if not (hole and math.hypot(c - hole[0], z - hole[1]) < r):
                put("box", BRICK if n % 3 else "f06458", (x, c, z), (.6, 1.14, .47), line=.03)
            y += 1.2; n += 1


def sc_hero():
    reset(); ground(-14, 12, -3, 11)
    wall_x(-3, -3, 11, 13, (4.4, 2.2), 2.5)
    q = random.Random(12)
    for _ in range(46):
        a = q.uniform(0, math.tau); f = q.uniform(0, 1); d = 1.6 + 3.4 * f + q.uniform(0, 1.2)
        p = (-2 + 8.5 * f, 4.4 + math.cos(a) * d * .9, max(.3, 2.4 + math.sin(a) * d * .7))
        put("box", q.choice([BRICK, BRICK, "f06458"]), p, V((.6, 1.1, .47)) * q.uniform(.35, 1.0), Q(*[q.uniform(0, 3) for _ in range(3)]), line=.03)
    spider((2.2, 4.5, 1.9), yaw=-.3, pitch=.5, height=.8, feet=POUNCE, mood="fierce", core=True, burn=1.6)
    for k, (x, y, z) in enumerate([(-2.6, 3.3, .2), (-1.2, 6.1, .7), (0.4, 2.2, 0), (-3.6, 5.2, .5), (1.2, 7.3, .0)]): nutling((x, y, z), .2 - .15 * k, 1.35)
    dust((-2.4, 4.4, 0), 14, 2.7, s=.8)
    for y, z, s in ((-16, 4.5, 9), (-30, 9, 14), (22, 10, 13), (0, 13, 9), (-24, -3, 12), (34, 1, 14)):
        put("ball", "ffffff", (-38, y, z), (4, s, s * .34), line=0); put("ball", "ffffff", (-37.5, y + s * .2, z + s * .13), (4, s * .5, s * .32), line=0)
    shoot("hero", (12.4, 1.2, 4.6), (0, 1.75, 2.2), 38, (2000, 1000))


def stack(at, h, cols, s=2.2, wob=.06, base=None, seed=1):
    q = random.Random(seed)
    for z in range(h):
        put("box", cols[z % len(cols)], V(at) + V((q.uniform(-wob, wob), q.uniform(-wob, wob), s * .26 + z * s * .54)), (s, s, s * .5), rz(q.uniform(-wob, wob) * 2), base, line=.045)


EYE, AT = (-9, -19, 17), (0, 0, 1.4)


def sc_loose():
    reset(); ground(-9, 9, -6, 6); clouds(16, (-40, 40, -10, 60), -12, 3)
    ground(13, 24, 0, 14, 0)
    lean = Matrix.Translation(V((6.2, 1.8, 0))) @ Matrix.Rotation(.42, 4, "Y")
    stack((0, 0, 0), 8, (CORAL, "f7f3e6"), 2.6, .05, lean); bolt((3.6, -2.6, .7), Q(1.1, .5, 0), 1.1)
    stack((-6, 3.6, 0), 6, (CRATE,), 1.9, .16, seed=5); stack((-2.6, 4.2, 0), 4, (CRATE, "ffb02e"), 1.9, .14, seed=6)
    stack((17, 6, 0), 5, ("35c9d6", "f7f3e6"), 2.4, .1, seed=2); wall(-6.5, -6, -1, 5)
    spider((1.6, -.8, 0), yaw=.35, height=1.05, pitch=-.42, feet=REAR, mood="fierce", core=True, line=.035)
    for k in range(4): nutling((-1.6 - k * .9, -2.2 - .5 * (k % 2), 0), .3, 1.15)
    rubble((4.4, -.6, 0), 10, 1.8, 1.5, (CORAL, "f7f3e6"), 3, .4); shoot("w_loose", EYE, (1.5, 0, 2.2), 36, (1200, 800))


def boiler(at, turn=None, s=1, color="ff8a3d", lid=True):
    b = Matrix.LocRotScale(V(at), turn or Quaternion(), V((s,) * 3))
    P = lambda *a, **k: put(*a, base=b, **{"line": .05, **k})
    P("cyl", color, (0, 0, 1.9), (2.6, 2.6, 2.4)); P("ball", color, (0, 0, 3.05), (2.6, 2.6, 1.7)); P("ball", color, (0, 0, .75), (2.6, 2.6, 1.5))
    for z in (1.1, 2.7): P("cyl", "8c3b52", (0, 0, z), (2.74, 2.74, .22))
    P("cyl", "fff2d8", (0, -1.32, 1.95), (.9, .9, .16), rx(math.pi / 2)); P("box", "8c3b52", (.08, -1.43, 2.02), (.07, .04, .4), Q(0, .8, 0), line=0)
    if lid: bolt((0, 0, 3.95), None, 1.2, b)


def puff(at, n, spread, s, seed=1, color="ffffff"):
    q = random.Random(seed)
    for k in range(n): put("ball", color, V(at) + V([q.uniform(-1, 1) * spread * (.5 if i == 2 else 1) for i in range(3)]), s * q.uniform(.6, 1.3), line=.03)


def sc_steam():
    reset("ff9f5a"); T = dict(side="5a2a4a", tiles=("e8b08c", "dc9f7e")); ground(-9, 9, -6, 6, **T); ground(-22, -12, 3, 14, -1, **T); ground(12, 26, 2, 16, -1, **T)
    boiler((-5.6, 3.2, 0), color="ff7f3d"); boiler((5.8, 3.4, 0), s=1.2, color="f2683c"); boiler((18, 8, -1), s=1.4, color="ffb347"); boiler((-17, 8, -1), s=1.2, color="f2683c")
    for z in (.8, 1.7): rod((-4.4, 3.4, z), (4.4, 3.4, z), .5, "b5495b", line=.04)
    boiler((.6, 5.2, 5.6), Q(.25, .5, 0), .95, "ffb347", lid=False)
    d = V((-.5, -.2, -1)).normalized()
    for k in range(5): puff(V((.4, 5.2, 5.3)) + d * (.5 + k * .9), 3, .25 + .12 * k, .8 + .22 * k, k)
    bolt((3.4, -3.4, .25), Q(1.3, .3, 0), 1.2)
    spider((-1.4, -1.8, 0), yaw=.7, height=.5, feet=WIND, mood="wide", core=True, line=.035)
    for k in range(3): nutling((-4.4 - k * .95, -3.0 - .5 * (k % 2), 0), .4, 1.15)
    puff((-26, 40, -8), 16, 16, 9, 4, "ffd2a6"); puff((22, 40, -8), 16, 16, 9, 7, "ffd2a6"); shoot("w_steam", EYE, (.5, 0, 3.2), 42, (1200, 800))


def hung(at, size, tilt=(0, 0), top=9, tiles=("ffd9ec", "ffc6e0"), side="a34a9a"):
    b = Matrix.Translation(V(at)) @ Matrix.Rotation(tilt[0], 4, "X") @ Matrix.Rotation(tilt[1], 4, "Y"); x, y = size
    put("box", side, (0, 0, -.35), (x, y, .7), None, b, line=.05); put("box", tiles[0], (0, 0, .02), (x - .3, y - .3, .06), None, b, line=0)
    hook = V((at[0], at[1], top))
    for i in (-1, 1):
        for j in (-1, 1): rod(b @ V((i * x * .45, j * y * .45, 0)), hook, .09, "3a1f4d", line=0)
    put("ball", "3a1f4d", hook, .5, line=0)
    return b


def sc_cable():
    reset("ff9ec8")
    hung((-5.4, 0, 0), (8, 6), (.05, -.05), 8.6); b = hung((3.6, 1.2, .2), (6.4, 5), (.02, .2), 9)
    c = hung((12.4, 4.6, 3.0), (6, 5), (-.1, -.16), 11.5); hung((-13, 9, 4), (6, 5), (.1, .1), 13); hung((2, 14, 5), (7, 5), (0, -.08), 15)
    Y = "ffd23a"
    for x, y, h in ((-11.6, -.8, 9.2), (9, 9.4, 12.4)):
        put("box", Y, (x, y, h / 2 - 10), (.9, .9, h + 20), line=.05)
    put("box", Y, (-2.6, .4, 9.2), (19, .7, .7), rz(.133), line=.05); put("box", Y, (10.7, 7, 11.9), (9, .7, .7), rz(-.95), line=.05)
    for bb, p, col in ((c, (0, 1, 0), "7a5cff"), (Matrix.Translation(V((-13, 9, 4))), (0, 0, 0), "35c9d6"), (Matrix.Translation(V((2, 14, 5))), (0, 0, 0), CORAL)):
        put("box", "fff7fb", V(p) + V((0, 0, 1)), (2.6, 2.2, 2), None, bb, line=.05); put("cyl", col, V(p) + V((0, 0, 2.4)), (3.4, 3.4, .5), None, bb, line=.05); put("box", "3a1f4d", V(p) + V((0, -1.12, .7)), (.8, .06, 1.3), None, bb, line=0)
    spider((.2, 0, .02), yaw=.1, feet=WALK, mood="wide", core=True, line=.035, base=b); crate((-7.4, 1.6, .1), 1.4, .3); crate((-5.6, 1.9, .1), 1.4, .1)
    for k in range(4): nutling((-2.4 - k * .95, -.9 + .4 * (k % 2), .15), .15, 1.15)
    bolt((3.6, 1.2, 9.6), None, 1.0); puff((0, 60, -20), 26, 40, 15, 5, "ffe1ef"); shoot("w_cable", (-7, -22, 15), (1.2, 1, 4.0), 40, (1200, 800))


def sc_frost():
    reset("bfe4f2"); T = dict(side="4f9db8", tiles=("f4fbff", "e4f3fa")); ground(-10, 10, -7, 7, **T); ground(-26, -14, 6, 18, 1, **T); ground(14, 28, 5, 20, 1, **T)
    q = random.Random(5); c = V((1.0, .2, .06))
    for k in range(11):
        a = k * math.tau / 11 + q.uniform(-.2, .2); p = c
        for j in range(5):
            n = p + V((math.cos(a), math.sin(a), 0)) * q.uniform(.9, 1.7); a += q.uniform(-.5, .5)
            if abs(n.x) > 9.6 or abs(n.y) > 6.6: break
            rod(p, n, .2 - .03 * j, "1f6f8f", line=0); p = n
    for at, s in (((-6, 3.8, 0), 3.0), ((7, 3.6, 0), 3.4), ((21, 12, 1), 4)):
        put("box", "8fd8f2", V(at) + V((0, 0, s / 2)), s, rz(.2), line=.05, alpha=.55)
        if s < 4: nutling(V(at) + V((0, 0, .5)), -1.8, 2.1)
    for k in range(5): put("hex", "d6f1fb", (4.4 + .55 * k, 1.2 + .7 * k, 3.2 + .5 * math.sin(k * 2)), V((.9, .9, .3)) * q.uniform(.6, 1.2), Q(q.random() * 3, q.random() * 3, 0), line=.03)
    rubble((3.6, -2.0, 0), 14, 2.0, 2.4, ("bfe9f8", "ffffff"), 9, .5); nutling((4.4, -3.2, .5), -2.2, 1.3); nutling((2.8, -4.0, 0), -1.4, 1.3)
    for k in range(6): put("cyl", "ffffff", (-9 + k * 1.1, 6.6, 1.2 + (k * 7 % 3) * .5), (.7, .7, 2.4 + (k * 7 % 3)), line=.04)
    spider((-1.4, -.6, 0), yaw=.3, height=.7, pitch=.18, feet={0: (.6, 0, 0), 5: (.6, 0, 0)}, mood="fierce", core=True, line=.035)
    puff((0, 60, -20), 20, 40, 15, 5, "e6f5fb"); shoot("w_frost", EYE, (.6, 0, 1.4), 36, (1200, 800))


def sc_hull():
    reset("171a45"); front_sun(); w = Matrix.Translation(V((0, 0, 0))) @ Matrix(((0, 1, 0, 0), (0, 0, -1, 0), (1, 0, 0, 0), (0, 0, 0, 1)))
    # On `w`, x is up the wall and z comes out of it.
    for i in range(-3, 7):
        for j in range(-4, 5):
            put("box", ("4650a8", "3d4798")[(i + j) % 2], (i * 3, j * 3, -.5), (2.86, 2.86, 1), None, w, line=.04)
            for a in (-1, 1): put("ball", "6b76d6", (i * 3 + 1.1, j * 3 + a * 1.1, .0), .24, None, w, line=0)
    for j in (-1.5, 1.5): put("box", "ff4fd0", (4, j * 3, .06), (40, .42, .12), None, w, line=0, glow=True)
    ground(-14, 14, -9, -.2, -4, side="2a2f70", tiles=("4d58b8", "434ea6"))
    spider((3.8, .4, 0), yaw=.12, feet=WALK, mood="calm", core=True, line=.035, base=w)
    for f in ((5.6, 1.0), (4.0, -1.8), (2.2, 1.5)):
        for k in range(4): put("ball", "ff9be8", (f[0] + .3 * math.cos(k * 1.6), f[1] + .3 * math.sin(k * 1.6), .1), .12, None, w, line=0, glow=True)
    for k in range(4): nutling((.4 - k * 1.05, .3 - .35 * (k % 2), 0), .05, 1.2, base=w)
    put("ball", "f4f0d8", (22, 50, 19), 15, line=0, glow=True); q = random.Random(2)
    for _ in range(60): put("ball", "ffffff", (q.uniform(-60, 60), 70, q.uniform(-20, 50)), q.uniform(.2, .55), line=0, glow=True)
    for x in (-8, 8): put("cyl", CYAN, (x, -1.0, 6), (.7, .7, 1.2), line=.05, glow=True)
    bolt((7.6, -5.2, 0), None, 1.3, w); shoot("w_hull", (-15, -17, 2.5), (1.6, 0, 3.6), 36, (1200, 800))


def stamper(at, s=1, yaw=0, up=0):
    b = Matrix.Translation(V(at)) @ Matrix.Rotation(yaw, 4, "Z") @ Matrix.Scale(s, 4); P = lambda *a, **k: put(*a, base=b, **{"line": .035, **k})
    P("box", DARK, (0, 0, .15), (1.3, 1.3, .3)); P("cyl", "c9cfe8", (0, 0, .7), (.42, .42, .9)); P("box", "7a5cff", (0, 0, 1.75), (1.4, 1.4, 1.3)); P("box", "5b3fe0", (0, 0, 2.5), (1.6, 1.6, .28))
    P("box", VISOR, (.7, 0, 1.8), (.06, 1.05, .42)); [P("box", "fff2a8", (.75, y * .26, 1.82), (.05, .34, .12), rx(y * .35), line=0, glow=True) for y in (-1, 1)]


def clamp(at, s=1, yaw=0):
    b = Matrix.Translation(V(at)) @ Matrix.Rotation(yaw, 4, "Z") @ Matrix.Scale(s, 4); P = lambda *a, **k: put(*a, base=b, **{"line": .035, **k})
    P("ball", "ff8a3d", (0, 0, .75), (1.4, 1.5, 1.1)); P("cyl", VISOR, (.62, 0, .95), (.55, .55, .1), ry(1.3)); P("cyl", "fff2a8", (.68, 0, .97), (.3, .3, .1), ry(1.3), line=0, glow=True)
    for y in (-1, 1):
        P("box", "e06a22", (.75, y * .85, .55), (1.1, .36, .5), rz(y * .35)); P("box", "e06a22", (1.4, y * .72, .55), (.8, .32, .46), rz(-y * .75)); P("cyl", DARK, (.2, y * .72, .55), (.4, .4, .56))
        for x in (-.4, .25): P("ball", DARK, (x, y * .5, .16), .32)


def skimmer(at, s=1, yaw=0):
    b = Matrix.Translation(V(at)) @ Matrix.Rotation(yaw, 4, "Z") @ Matrix.Scale(s, 4); P = lambda *a, **k: put(*a, base=b, **{"line": .035, **k})
    for k in range(12): P("box", "1d9aa8", (math.cos(k * .5236) * .92, math.sin(k * .5236) * .92, .62), (.34, .26, .2), rz(k * .5236))
    P("cyl", "35c9d6", (0, 0, .62), (1.7, 1.7, .26)); P("ball", "f7f3e6", (0, 0, .75), (.8, .8, .6)); [P("ball", "fff2a8", (.35, y * .16, .86), .14, line=0, glow=True) for y in (-1, 1)]
    P("cyl", "fff2a8", (0, 0, .3), (.7, .7, .08), line=0, glow=True)


def sc_foes():
    reset(); put("box", MINT, (0, 0, -.05), (60, 60, .1), line=0)
    roller((0, -5.1, 0), .85, .7); stamper((0, -1.9, 0), 1, -.25); clamp((-.2, 1.5, 0), 1.1, -.3); skimmer((0, 5.0, 0), 1.15, -.1)
    shoot("foes", (15, .6, 7), (0, 0, 1.1), 19, (1600, 560))


def girder(a, b, w=1.1, c="ffc23d"):
    a, b = V(a), V(b); put("box", c, (a + b) / 2, (w, w, (b - a).length), (b - a).to_track_quat("Z", "Y"), line=.07)


def sc_machine():
    reset(); ground(-16, 16, -9, 9); ground(-40, -24, 14, 30, 3); ground(22, 40, 14, 32, 5)
    b = Matrix.Translation(V((1, 5, 8.4))) @ Matrix.Rotation(.12, 4, "Y") @ Matrix.Rotation(-.05, 4, "X")
    put("box", CRATE, (0, 0, 0), (9, 6, 3), None, b, line=.08); put("box", CORAL, (0, 0, 1.7), (9.6, 6.6, .6), None, b, line=.08); put("box", "7a5cff", (0, 0, -1.8), (6, 4.6, .8), None, b, line=.08)
    put("box", VISOR, (-1.2, -3.05, .2), (4.6, .2, 1.3), None, b, line=.05); [put("cyl", "fff2a8", (-1.2 + k * 1.1, -3.2, .25), (.9, .9, .1), rx(math.pi / 2), b, line=0, glow=True) for k in (-1, 1)]
    for i in range(4):
        for j in range(3 - i // 2): put("box", CRATE if (i + j) % 2 else "35c9d6", (-2.6 + i * 1.8, .6, 2.9 + j * 1.75), 1.7, rz(.1 * (i - j)), b, line=.05)
    for x, y, gone in ((-1, -1, 0), (1, -1, 1), (-1, 1, 0), (1, 1, 0)):
        hip = b @ V((x * 4.6, y * 2.6, -.4)); knee = hip + V((x * 3.4, y * 1.2, 2.0)); foot = V((knee.x + x * 1.4, knee.y - .4, .5))
        if gone:
            rubble((10, -3, 0), 12, 2.6, 1.4, (CRATE, CORAL, "7a5cff"), 4, .8); girder((8, -5.4, .6), (14.4, -3.6, .6)); bolt((5.4, -5.6, .3), Q(1.2, .4, 0), 1.7); bolt((0, 0, 0), None, .01)
        else:
            girder(hip, knee, 1.2); girder(knee, foot, 1.0, "7a5cff"); put("box", DARK, foot - V((0, 0, .2)), (2.6, 2.6, .7), line=.07); bolt(hip + V((0, -1.0 if y < 0 else .9, .2)), rx(math.pi / 2), 1.6)
    s0 = b @ V((-3.6, -2.8, .6)); el = V((-10.5, -3.2, 9.6)); tip = V((-9.6, -6.2, 4.2))
    girder(s0, el, 1.5); girder(el, tip, 1.2, CORAL); bolt(el + V((0, -.9, .2)), rx(math.pi / 2), 1.8)
    for k in (-1, 1): girder(tip, tip + V((k * 1.5, -.6, -1.4)), .7, DARK); girder(tip + V((k * 1.5, -.6, -1.4)), tip + V((k * .5, -.8, -2.8)), .6, DARK)
    d = (el - s0).normalized(); side = V((0, 0, 1)).cross(d).normalized(); up = d.cross(side)
    m = Matrix.Translation(s0 + (el - s0) * .52 + up * .78) @ Matrix((d, side, up)).transposed().to_4x4()
    spider((0, 0, 0), yaw=0, feet={**WALK, 1: (0, -.7, -.2), 4: (0, .7, -.2)}, mood="fierce", core=True, line=.04, base=m)
    for k in range(4): nutling((-4.6 - k * 1.3, -7.0 + .5 * (k % 2), 0), .8, 1.4)
    clouds(14, (-60, 60, 20, 80), -8, 6); shoot("machine", (-13, -27, 6.5), (-.8, 0, 6.0), 40, (1600, 1000))


def sc_coop():
    reset(); ground(-10, 10, -7, 9); clouds(12, (-50, 50, 10, 60), -10, 4); ground(-30, -18, 16, 30, 2)
    for z in range(6): put("box", "f7f3e6" if z % 2 else CORAL, (4.4, 4.6, 1.3 + z * 2.6), (5.4, 5.4, 2.5), rz(.02 * z), line=.07)
    bolt((3.3, .9, 1.7), Q(math.pi / 2, 0, -.15), 3.0)
    a = dict(core=True, line=.035, height=1.0, pitch=-.4, feet={0: (.35, -.1, 1.9), 5: (.35, .1, 1.9)}, mood="fierce")
    spider((.9, -2.0, 0), yaw=1.05, **a); spider((4.6, -2.3, 0), yaw=1.75, **a, **FRIEND)
    for k in range(6): nutling((-1.8 - (k % 3) * 1.2, -4.4 + (k // 3) * 1.3, .3 * (k % 2)), .7, 1.25)
    dust((1, -3.2, 0), 7, 1.1, s=.35); dust((5, -3.6, 0), 7, 1.1, 4, s=.35); shoot("coop", (-7, -17, 12), (1.8, .8, 2.7), 36, (1200, 800))


def sc_towers():
    reset("ffd25e")
    for s, c in ((-1, CYAN), (1, CORAL)):
        x = s * 10; ground(x - 6, x + 6, -5, 6, side="b9763a", tiles=("fff3cf", "ffe9b3"))
        b = Matrix.Translation(V((x + s * 2, 2, 0)))
        if s < 0:
            for z in range(8): put("box", c if z % 2 else "ffffff", (0, 0, .8 + z * 1.6), (3, 3, 1.5), rz(.02 * z), b, line=.05)
            for k in (-1, 1): bolt((k, -1.7, .8), rx(math.pi / 2), 1, b)
        else:
            for z in range(8):
                f = max(0, z - 1) / 6; put("box", c if z % 2 else "ffffff", (-f * f * 8.4, -.2 * f, .8 + z * 1.6 - f * f * 3.4), (3, 3, 1.5), Q(.1 * f, -1.25 * f, .3 * f), b, line=.05)
            bolt((x - 1.4, -3.4, .3), Q(1.2, .3, 0), 1.1)
    k = dict(core=True, line=.04)
    spider((-8.4, -2.4, 0), yaw=.2, feet=WIND, height=.5, charge=0, mood="calm", **k); spider((8.0, -.8, 2.0), yaw=math.pi - .2, feet=POUNCE, pitch=-.1, burn=1.6, mood="fierce", **k)
    spider((13.6, -2.6, 0), yaw=2.6, feet=WALK, mood="wide", **k, **FRIEND); spider((-13.6, -2.2, 0), yaw=.5, height=1.05, pitch=-.42, feet=REAR, mood="fierce", **k, **FRIEND)
    clouds(16, (-60, 60, 0, 80), -14, 8); shoot("towers", (0, -30, 21), (0, .5, 3.4), 38, (1600, 900))


def sc_nutrush():
    reset("2f55d4"); R = 1.6
    for a in range(-6, 7):
        for c in range(-6, 7):
            if abs(a + c) <= 6: put("hex", ("4cc3b6", "46bcaf")[(a - c) % 3 % 2], (R * 1.5 * a, R * math.sqrt(3) * (c + a / 2), -.5), (2 * R * .97, 2 * R * .97, 1), line=.015)
    k = dict(core=True, line=.04)
    def trail(cx, cy, r, a0, n, sg=1):
        for i in range(n):
            a = a0 - sg * (.42 + i * .19); nutling((cx + r * math.cos(a), cy + r * math.sin(a), .12 * (i % 2)), a + sg * math.pi / 2, 1.2)
    for r, a0, n, who in ((9.2, 2.5, 9, {}), (8.8, -.5, 6, YELLOW)):
        trail(0, 0, r, a0, n); spider((r * math.cos(a0), r * math.sin(a0), 0), yaw=a0 + math.pi / 2, feet=WALK, mood="happy" if not who else "calm", **k, **who)
    spider((-2.2, -1.6, 0), yaw=.35, height=.7, pitch=.16, feet={0: (.6, 0, 0), 5: (.6, 0, 0)}, mood="fierce", **k, **VIOLET)
    for d in (3.0, 4.8): put("ring", "ffffff", (.8, -.5, .08), (d, d, .5), line=0, glow=True)
    spider((4.2, .8, .25), yaw=.3, feet=POUNCE, roll=.3, mood="wide", **k, **FRIEND)
    q = random.Random(7)
    for i in range(11): nutling((1.4 + q.uniform(-2.6, 3.4), q.uniform(-3.2, 4.2), q.uniform(.6, 3.2)), q.uniform(0, 6), 1.2)
    shoot("nutrush", (0, -21, 23), (0, -.4, 0), 36, (1600, 900))


def sc_map():
    reset("7cc6ff"); R = 3.0
    pal = [("a9e0c4", ISLAND)] * 3 + [("ffb27a", "8c3b52")] * 2 + [("ffc6e0", "a34a9a")] + [("f0faff", "4f9db8")] * 2 + [("4d58b8", "2a2f70")]
    at = [(-15, -8, 0), (-8.6, -9.4, .4), (-2.4, -6.6, .8), (4, -8, 1.2), (10.4, -5, 1.8), (6.6, 1, 2.4), (-.4, 2.6, 3), (-6.6, 6.4, 3.8), (1.4, 10, 4.8)]
    for i, (p, (top, side)) in enumerate(zip(at, pal)):
        p = V(p); put("hex", side, p - V((0, 0, .9)), (2 * R, 2 * R, 1.8), line=.08); put("hex", top, p + V((0, 0, .03)), (1.86 * R, 1.86 * R, .1), line=0)
        if i: 
            a = V(at[i - 1]); d = p - a; n = 5
            for k in range(n): put("box", PLANK, a + d * (.42 + .16 * k / (n - 1)) + V((0, 0, .05)), (.42, 1.2, .16), rz(math.atan2(d.y, d.x)), line=.03)
    A = lambda i, *o: V(at[i]) + V(o)
    stack(A(0, .6, 1.2, 0), 3, (CRATE,), 1.2, .1); stack(A(1, .8, .9, 0), 5, (CORAL, "f7f3e6"), 1.3, .04); stack(A(2, -1, 1.3, 0), 2, (CRATE,), 1.1, .1)
    boiler(A(3, .9, .8, 0), s=.62); boiler(A(3, -1.2, .7, 0), s=.45, color="ffb347"); boiler(A(4, .3, .8, 0), s=.85, color="f2683c")
    b = hung(A(5, .4, .4, 1.8), (2.6, 2), (.1, .12), at[5][2] + 5); put("box", "ffd23a", A(5, -2, 1.4, 2.4), (.3, .3, 4.8), line=.04); put("box", "ffd23a", A(5, -.6, .9, 4.9), (3.4, .3, .3), rz(-.35), line=.04)
    for i, o in ((6, (.8, .8, .8)), (7, (-.9, .7, .7)), (7, (1.0, 1.0, .5))): put("box", "8fd8f2", A(i, *o), 1.0 + o[2] * .8, rz(.3), line=.04, alpha=.6)
    put("box", "4650a8", A(8, .2, 1.4, 1.5), (4.2, .5, 3), line=.05); put("box", "ff4fd0", A(8, .2, 1.12, 1.5), (.3, .08, 3), line=0, glow=True)
    spider(A(2, .6, -.7, .05), yaw=.4, feet=WALK, core=True, line=.05, mood="happy")
    for k in range(5): nutling(A(2, -1.2 - k * .75, -1.2 - .25 * k + .3 * (k % 2), .05 - .05 * k), .4, 1.0)
    clouds(30, (-34, 34, -26, 34), -7, 12); shoot("worldmap", (0, -27, 27), (-1.6, .3, 1.2), 38, (1600, 1000))


def treat(name, style):
    STYLE["now"] = style; reset({"flat": "ffe9b8", "shade": "6fc3ff"}.get(style, "6fc3ff"))
    if style == "soft": bpy.data.objects["sun"].data.angle = .5
    ground(-12, 26, -7, 7); wall_x(6, -7, 7, 6, (.4, 1.2), 2.0); rubble((7.6, .4, 0), 34, 3.4, 3.6, (BRICK, "f06458"), 5, .5)
    for i in range(3): crate((1.6 - i * 2.6, 4.6 - i * .5, 0), 1.0, i); crate((-1.2 + i, -4.8, 0), 1.0, .4 + i)
    spider((4.4, .4, .5), yaw=.05, feet=POUNCE, pitch=-.1, mood="fierce", core=True, burn=1.6, line=.035); dust((2.2, .4, 0), 9, 1.3, s=.5)
    for k in range(3): nutling((-1.0 - k * 1.1, .8 - .7 * (k % 2), .2 * (k % 2)), .05, 1.2)
    clouds(14, (-10, 60, -40, 40), -14, 3)
    p = math.radians(50); d = 15; shoot(name, (6.0 - d * math.cos(p), -3.5, d * math.sin(p)), (5.4, 0, .4), 40, (1200, 800)); STYLE["now"] = "cel"


def sc_cel(): treat("t_cel", "cel")
def sc_flat(): treat("layer-flat", "flat")
def sc_shade(): treat("layer-shade", "shade")
def sc_soft(): treat("t_soft", "soft")


if __name__ == "__main__":
    for n in WANT or [k[3:] for k, v in list(globals().items()) if k.startswith("sc_") and v.__module__ == "__main__"]:
        globals()["sc_" + n]()
