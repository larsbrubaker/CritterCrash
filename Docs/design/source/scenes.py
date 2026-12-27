"""The Blender renders of the ObliterHex design plan (Docs/design/index.html).

The spider's sizes and colours are the lab's (crates/spider-lab/src/spider.rs and lab.json), drawn
in three flat bands of light with an inverted-hull ink outline, as the lab draws it.

    Blender -b --factory-startup -P scenes.py -- <out folder> [scene ...]

Scenes: shell moves cameras fall course phone hexdrop cast letters. No scene name renders them all.
"""
import bpy, json, math, os, random, sys
from mathutils import Euler, Matrix, Quaternion, Vector
from bpy_extras.object_utils import world_to_camera_view

args = sys.argv[sys.argv.index("--") + 1:]
OUT, WANT = args[0], args[1:]
# How everything is drawn: "cel" (the lab's look), "soft" (no outline), or the two layers comic.py
# prints a comic from: "flat" (colour and heavy ink, no shade) and "shade" (the shade alone).
STYLE = {"now": "cel"}

WHITE, DECK, CORAL, DARK, VISOR, CYAN = "fbfcff", "dfe6f5", "ff6b6b", "2b2f3a", "141a2c", "38e8ff"
MINT, MINT2, ISLAND, CRATE, BRICK, PLANK, ROLLER, GOLD = (
    "a9e0c4", "98d3b6", "5b6fa8", "ffc23d", "ff7a6b", "e8b872", "ff4f79", "ffd23a")
V = Vector


def lin(h):
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return [x / 12.92 if x < .04045 else ((x + .055) / 1.055) ** 2.4 for x in c] + [1]


def reset(sky="6fc3ff"):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "BLENDER_EEVEE"
    s.eevee.taa_render_samples = 32
    s.view_settings.view_transform = "Standard"
    s.render.image_settings.file_format = "JPEG"
    s.render.image_settings.quality = 90
    w = bpy.data.worlds.new("w"); s.world = w; w.use_nodes = True
    # The camera sees the sky colour; the light on things is a plain neutral.
    n = w.node_tree; bg = n.nodes["Background"]; bg.inputs[0].default_value = lin(sky)
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.0; sun.data.angle = 0.01
    sun.rotation_euler = V((.45, .3, 1)).to_track_quat("Z", "Y").to_euler()
    s.collection.objects.link(sun)
    MATS.clear(); MESH.clear()


MATS, MESH = {}, {}


def toon(h, glow=False, alpha=1):
    if STYLE["now"] == "flat": glow = True
    if STYLE["now"] == "shade": h = "ffffff"
    key = (h, glow, alpha)
    if key in MATS:
        return MATS[key]
    m = bpy.data.materials.new(h); m.use_nodes = True
    t = m.node_tree; t.nodes.clear()
    out = t.nodes.new("ShaderNodeOutputMaterial"); em = t.nodes.new("ShaderNodeEmission")
    em.inputs[0].default_value = lin(h)
    if not glow:
        d = t.nodes.new("ShaderNodeBsdfDiffuse"); d.inputs[0].default_value = (1, 1, 1, 1)
        s = t.nodes.new("ShaderNodeShaderToRGB"); r = t.nodes.new("ShaderNodeValToRGB")
        r.color_ramp.interpolation = "CONSTANT"
        e = r.color_ramp.elements
        e[0].position = 0; e[0].color = (.27, .30, .52, 1)
        e[1].position = .46; e[1].color = (.66, .70, .88, 1)
        x = e.new(.72); x.color = (1, 1, 1, 1)
        mix = t.nodes.new("ShaderNodeMix"); mix.data_type = "RGBA"; mix.blend_type = "MULTIPLY"
        mix.inputs[0].default_value = 1; mix.inputs[7].default_value = lin(h)
        t.links.new(d.outputs[0], s.inputs[0]); t.links.new(s.outputs[0], r.inputs[0])
        t.links.new(r.outputs[0], mix.inputs[6]); t.links.new(mix.outputs[2], em.inputs[0])
        if STYLE["now"] == "soft":
            r.color_ramp.interpolation = "EASE"; e[0].color = (.42, .42, .62, 1); e[2].position = 1
    if alpha < 1:
        tr = t.nodes.new("ShaderNodeBsdfTransparent"); mx = t.nodes.new("ShaderNodeMixShader"); mx.inputs[0].default_value = alpha
        t.links.new(tr.outputs[0], mx.inputs[1]); t.links.new(em.outputs[0], mx.inputs[2]); t.links.new(mx.outputs[0], out.inputs[0])
        m.surface_render_method = "BLENDED"
    else:
        t.links.new(em.outputs[0], out.inputs[0])
    MATS[key] = m
    return m


def ink():
    if "ink" in MATS:
        return MATS["ink"]
    m = bpy.data.materials.new("ink"); m.use_nodes = True
    t = m.node_tree; t.nodes.clear()
    em = t.nodes.new("ShaderNodeEmission"); em.inputs[0].default_value = lin("161a2b")
    o = t.nodes.new("ShaderNodeOutputMaterial"); t.links.new(em.outputs[0], o.inputs[0])
    m.use_backface_culling = True; m.use_backface_culling_shadow = True
    MATS["ink"] = m
    return m


def mesh(kind):
    if kind in MESH:
        return MESH[kind]
    o = bpy.ops.mesh
    if kind == "box": o.primitive_cube_add(size=1)
    elif kind == "ball": o.primitive_uv_sphere_add(radius=.5, segments=32, ring_count=16)
    elif kind == "cyl": o.primitive_cylinder_add(radius=.5, depth=1, vertices=32)
    elif kind == "hex": o.primitive_cylinder_add(radius=.5, depth=1, vertices=6)
    elif kind == "ring": o.primitive_torus_add(major_radius=.44, minor_radius=.06, major_segments=40)
    elif kind == "nut":
        # A hexagonal nut: a hexagon with a round hole through it.
        n, vs, fs = 48, [], []
        for z in (-.5, .5):
            for k in range(n):
                a = k * math.tau / n
                b = (a % (math.tau / 6)) - math.tau / 12
                r = .5 * math.cos(math.tau / 12) / math.cos(b)
                vs.append((r * math.cos(a), r * math.sin(a), z))
            for k in range(n):
                a = k * math.tau / n
                vs.append((.25 * math.cos(a), .25 * math.sin(a), z))
        for k in range(n):
            j = (k + 1) % n; lo, li, ho, hi = 0, n, 2 * n, 3 * n
            fs += [(lo + k, lo + j, ho + j, ho + k), (li + j, li + k, hi + k, hi + j),
                   (ho + k, ho + j, hi + j, hi + k), (lo + j, lo + k, li + k, li + j)]
        me = bpy.data.meshes.new("nut"); me.from_pydata(vs, [], fs)
        ob = bpy.data.objects.new("nut", me); bpy.context.scene.collection.objects.link(ob)
        bpy.context.view_layer.objects.active = ob
    ob = bpy.context.object if kind != "nut" else ob
    me = ob.data
    if kind in ("ball", "cyl", "ring"):
        for p in me.polygons: p.use_smooth = kind != "cyl" or len(p.vertices) == 4
    bpy.data.objects.remove(ob)
    MESH[kind] = me
    return me


def put(kind, color, at, size, turn=None, base=None, line=.022, glow=False, alpha=1):
    """One shape, `size` across, in `base`'s space; `line` is its ink's width in metres."""
    m = Matrix.LocRotScale(V(at), turn or Quaternion(), V(size) if hasattr(size, "__len__") else V((size,) * 3))
    m = (base or Matrix()) @ m
    ob = bpy.data.objects.new(kind, mesh(kind).copy())
    ob.data.transform(m); ob.data.materials.append(toon(color, glow, alpha))
    if m.determinant() < 0: ob.data.flip_normals()
    bpy.context.scene.collection.objects.link(ob)
    if STYLE["now"] == "soft": line = 0
    if line:
        if STYLE["now"] in ("flat", "shade"): line *= 1.9
        ob.data.materials.append(ink())
        s = ob.modifiers.new("ink", "SOLIDIFY")
        s.thickness = line; s.offset = 1; s.use_flip_normals = True; s.material_offset = 1
        s.use_rim = False
    return ob


def rod(a, b, thick, color, base=None, **k):
    a, b = V(a), V(b)
    q = (b - a).to_track_quat("Z", "Y")
    return put("cyl", color, (a + b) / 2, (thick, thick, (b - a).length), q, base, **k)


rx, ry, rz = (lambda a, i=i: Quaternion([(1, 0, 0), (0, 1, 0), (0, 0, 1)][i], a) for i in range(3))


def spider(at=(0, 0, 0), yaw=0, height=.8, pitch=0, roll=0, feet=None, mood="calm", core=False,
           body=WHITE, trim=CORAL, eye=CYAN, burn=0, charge=0, line=.026, flip=False, base=None):
    """The lab's spider. `feet` moves a foot from its rest place: {leg: (dx, dy, dz)}. `core` is
    the proposed shell: a real nut with a hole, and the light in it that shows the wind-up; `flip` turns the eyes for a camera in front."""
    r, th = .9, .42
    root = (base or Matrix()) @ Matrix.Translation(V(at)) @ Matrix.Rotation(yaw, 4, "Z")
    # Down is the ground under it, which on a wall is not the world's.
    up = (root.to_3x3() @ V((0, 0, 1))).normalized()
    hull = root @ Matrix.Translation((0, 0, height)) @ Matrix.Rotation(pitch, 4, "Y") @ Matrix.Rotation(roll, 4, "X")
    P = lambda kind, c, p, s, t=None, **k: put(kind, c, p, s, t, hull, **{"line": line, **k})
    h = rz(math.pi / 6)
    if core:
        P("nut", body, (0, 0, .03), (2.04 * r, 2.04 * r, th * 1.25), h)
        P("nut", trim, (0, 0, -th * .5), (2.18 * r, 2.18 * r, th * .3), h)
        hot = [eye, "bff8ff", "ffffff"][min(2, int(charge * 2.99))]
        P("cyl", DARK, (0, 0, -.06), (.92 * r, .92 * r, th * .7), line=0)
        P("cyl", hot, (0, 0, .12), (.62 * r, .62 * r, th * .9), glow=True, line=.03)
        P("ring", DARK, (0, 0, th * .72), (1.06 * r, 1.06 * r, .9), line=0)
        if charge:
            for k in range(2):
                put("ring", hot, (0, 0, .06), (3.6 + 2.1 * k,) * 2 + (.3,), None, root, glow=True, line=0)
        eye_x, deck, wide = .74 * r, th * .67, 1.0
    else:
        P("hex", body, (0, 0, 0), (2 * r, 2 * r, th), h)
        P("hex", trim, (0, 0, -th * .42), (2.12 * r, 2.12 * r, th * .22), h)
        P("hex", DARK, (0, 0, -th * .68), (1.5 * r, 1.5 * r, th * .3), h)
        P("hex", DECK, (0, 0, th * .56), (1.45 * r, 1.45 * r, th * .16), h, line=0)
        P("ball", body, (-.3 * r, 0, th * .64), (.85 * r, .85 * r, 1.2 * th))
        for s in (-1, 1):
            t = rx(-s * .4) @ ry(.55)
            P("box", body, (-.62 * r, s * .5 * r, th * .64 + .2), (.62 * r, .07, .34), t)
            P("box", trim, (-.86 * r, s * .56 * r, th * .64 + .36), (.22 * r, .09, .2), t)
        eye_x, deck, wide = .56 * r, th * .652, 1.02
    face = r * math.sqrt(3) / 2
    P("box", CYAN, (-face - .03, 0, 0), (.08, .8 * r, .42 * th), glow=True)
    if burn:
        P("ball", "bdf6ff", (-face - burn / 2, 0, 0), (burn, .5 * r, .3 * th), glow=True, line=0)
    lean = ry(-.25 - .4 * min(1, burn))
    a = V((-.45 * r, -.6 * r, th * .6))
    rod(a, a + lean @ V((0, 0, .9)), .05, DARK, hull, line=.012)
    P("ball", trim, a + lean @ V((0, 0, .92)), .17, glow=True)
    if core:
        # One face on the nut's front edge, tipped forward: seen from in front and from behind.
        face_at = hull @ Matrix.Translation((.8 * r, 0, th * .62)) @ Matrix.Rotation(.3, 4, "Y")
        put("box", VISOR, (0, 0, 0), (.5 * r, 1.16 * r, .3), None, face_at, line=line)
    else:
        P("box", VISOR, (eye_x, 0, deck + .012), (.46 * r, wide * r, .03))
    z = deck + .03
    if core:
        eye_x, z = 0, .165
        def E(p, s, t=None, kind="box"):
            if p[0] != F:
                put(kind, eye, (-p[0] if flip else p[0], p[1], p[2]), s, t.inverted() if flip and t else t, face_at, glow=True, line=0)
    else:
        P("box", VISOR, (face + .02, 0, .03), (.06, .95 * r, .6 * th), line=0)
        E = lambda p, s, t=None, kind="box": P(kind, eye, p, s, t, glow=True, line=0)
    F = face + .06
    for s in (-1, 1):
        y = s * .25 * r
        if mood in ("calm", "wide"):
            d = (.34 if mood == "wide" else .25) * r
            E((eye_x, y, z), (d, d, .03), None, "cyl"); E((F, y, .04), (d * .75, d * .75, .03), ry(math.pi / 2), "cyl")
        elif mood == "fierce":
            E((eye_x, y, z), (.085, .32 * r, .03), rz(-s * .45)); E((F, y, .05), (.03, .3 * r, .08), rx(s * .4))
        elif mood == "happy":
            for k in (-1, 1):
                E((eye_x, y + k * .075 * r, z), (.06, .2 * r, .03), rz(k * .7)); E((F, y + k * .07 * r, .05), (.03, .18 * r, .055), rx(-k * .7))
        elif mood == "ouch":
            for k in (-1, 1):
                E((eye_x + k * .05 * r, y, z), (.055, .24 * r, .03), rz(-s * k * .5))
    for i in range(6):
        ang = math.radians(30 + 60 * i)
        d = V((math.cos(ang), math.sin(ang), 0))
        m0 = hull @ (d * .8); off = V((feet or {}).get(i, (0, 0, 0)))
        foot = root @ (V((d.x * 2.0, d.y * 2.0, .15)) + off)
        out = foot - m0; out -= up * out.dot(up); out.normalize()
        m1 = m0 + out * .22; to = foot - m1
        D = min(to.length, 1.84); to = to.normalized()
        ca = (.8 ** 2 + D * D - 1.05 ** 2) / (2 * .8 * D); ca = max(-1, min(1, ca))
        axis = to.cross(up).normalized()
        knee = m1 + (Quaternion(axis, math.acos(ca)) @ to) * .8
        end = m1 + to * D
        t = .08
        rod(m0, m1, 2.8 * t, DARK, line=line); rod(m1, knee, 2.5 * t, body, line=line); rod(knee, end, 1.9 * t, body, line=line)
        put("ball", trim, m0, 2.8 * t * 1.7, line=line); put("ball", DARK, m1, 2.5 * t * 1.35, line=line)
        put("ball", trim, knee, 1.9 * t * 1.9, line=line); put("ball", trim, end, .31, line=line)
        u = (knee - end).normalized(); rod(end + u * .1, end + u * .2, 1.9 * t * 1.7, DARK, line=line)


def nutling(at, yaw=0, s=1, color=GOLD, base=None):
    b = (base or Matrix()) @ Matrix.Translation(V(at)) @ Matrix.Rotation(yaw, 4, "Z") @ Matrix.Scale(s, 4)
    put("nut", color, (0, 0, .34), (.62, .62, .34), rz(math.pi / 6) , b, line=.024)
    for y in (-1, 1):
        put("ball", DARK, (.03, y * .17, .09), (.17, .15, .18), None, b)
        put("cyl", VISOR, (.275, y * .12, .37), (.12, .12, .03), ry(math.pi / 2), b, line=0)
        put("ball", "ffffff", (.295, y * .12 + .02, .4), .035, None, b, line=0, glow=True)


def bolt(at, turn=None, s=1, base=None):
    """A gold bolt: what every machine here hangs on."""
    b = (base or Matrix()) @ Matrix.LocRotScale(V(at), turn or Quaternion(), V((s,) * 3))
    put("hex", GOLD, (0, 0, .2), (.95, .95, .36), None, b, line=.035)
    put("cyl", "fff0a8", (0, 0, .4), (.55, .55, .06), None, b, line=0, glow=True)
    put("cyl", "ffe9a0", (0, 0, -.25), (.5, .5, .7), None, b)


def ground(x0, x1, y0, y1, top=0, thick=2.4, side=ISLAND, tiles=(MINT, MINT2), tile=2):
    put("box", side, ((x0 + x1) / 2, (y0 + y1) / 2, top - thick / 2), (x1 - x0, y1 - y0, thick), line=.07)
    i = x0
    while i < x1 - .01:
        j = y0
        while j < y1 - .01:
            a, b = min(i + tile, x1), min(j + tile, y1)
            put("box", tiles[int(round(i / tile) + round(j / tile)) % 2], ((i + a) / 2, (j + b) / 2, top + .01),
                (a - i - .06, b - j - .06, .05), line=0)
            j += tile
        i += tile


def crate(at, s=.8, yaw=0, color=CRATE, base=None):
    put("box", color, (V(at) + V((0, 0, s / 2))), s, rz(yaw), base, line=.035)


def wall(x, y0, y1, rows=5, axis="y", color=BRICK, gap=None):
    n = 0
    for r in range(rows):
        k = y0 - (.6 if r % 2 else 0)
        while k < y1:
            c = k + .6
            if not (gap and abs(c - gap) < 1.5 + .4 * (r / rows)):
                at = (x, c, .25 + r * .5) if axis == "y" else (c, x, .25 + r * .5)
                put("box", color if (n % 3) else "f06458", at, (.6, 1.14, .47) if axis == "y" else (1.14, .6, .47), line=.03)
            k += 1.2; n += 1


def rubble(at, n=16, spread=2.4, up=2.0, colors=(BRICK, "f06458"), seed=3, s=.34):
    q = random.Random(seed)
    for _ in range(n):
        a = q.uniform(0, math.tau); d = q.uniform(.3, spread)
        p = V(at) + V((math.cos(a) * d, math.sin(a) * d, q.uniform(.1, up)))
        put("box", q.choice(colors), p, q.uniform(.5, 1.2) * s, Euler([q.uniform(0, 3) for _ in range(3)]).to_quaternion(), line=.02)


def roller(at, r=.55, spin=0):
    b = Matrix.Translation(V(at) + V((0, 0, r))) @ Matrix.Rotation(spin, 4, "X")
    put("ball", ROLLER, (0, 0, 0), 2 * r, None, b, line=.035)
    put("cyl", DARK, (0, 0, 0), (2.06 * r, 2.06 * r, .44 * r), None, b, line=0)
    for s in (-1, 1): put("ball", "fff2a8", (0, 0, s * r * .92), .55 * r, None, b, line=0, glow=True)


def clouds(n, box, z, seed=1):
    q = random.Random(seed)
    for _ in range(n):
        s = q.uniform(6, 15)
        put("ball", "ffffff", (q.uniform(box[0], box[1]), q.uniform(box[2], box[3]), z - q.uniform(0, 12)), (s, s * 1.6, s * .4), line=0)


def dust(at, n=8, r=1.0, seed=2, s=.3):
    q = random.Random(seed)
    for k in range(n):
        a = k * math.tau / n + q.uniform(-.2, .2)
        put("ball", "ffffff", V(at) + V((math.cos(a) * r, math.sin(a) * r, .15)), q.uniform(.6, 1.3) * s, line=.015)


def shoot(name, eye, target, lens=40, size=(1600, 900), ortho=None, pins=None):
    s = bpy.context.scene
    c = bpy.data.objects.new("cam", bpy.data.cameras.new("cam")); s.collection.objects.link(c); s.camera = c
    c.location = eye; c.rotation_euler = (V(target) - V(eye)).to_track_quat("-Z", "Y").to_euler()
    c.data.clip_end = 600
    if ortho: c.data.type = "ORTHO"; c.data.ortho_scale = ortho
    else: c.data.sensor_fit = "VERTICAL"; c.data.angle_y = math.radians(lens)
    s.render.resolution_x, s.render.resolution_y = size
    s.render.filepath = os.path.join(OUT, name + ".jpg")
    bpy.context.view_layer.update()
    if pins:
        r = {k: [round(100 * v, 2) for v in (lambda q: (q.x, 1 - q.y))(world_to_camera_view(s, c, V(p)))] for k, p in pins.items()}
        json.dump(r, open(os.path.join(OUT, name + "-pins.json"), "w"))
    bpy.ops.render.render(write_still=True)


WALK = {0: (.45, 0, .5), 2: (.45, 0, .45), 4: (.45, 0, .5), 1: (-.2, 0, 0), 3: (-.2, 0, 0), 5: (-.2, 0, 0)}
POUNCE = {0: (.9, -.1, .75), 5: (.9, .1, .75), 1: (-.5, .2, .3), 4: (-.5, -.2, .3), 2: (-1.0, .1, .35), 3: (-1.0, -.1, .35)}
WIND = {0: (.15, .25, 0), 5: (.15, -.25, 0), 1: (0, .3, 0), 4: (0, -.3, 0), 2: (-.2, .2, 0), 3: (-.2, -.2, 0)}
REAR = {0: (.0, -.25, 2.5), 5: (.0, .25, 2.5)}


def sc_shell():
    reset("6fc3ff"); ground(-14, 14, -14, 14)
    spider((0, -2.7, 0), yaw=-.3, mood="calm"); spider((0, 2.7, 0), yaw=-.3, mood="calm", core=True)
    shoot("shell", (9.2, 0, 6.6), (0, 0, .55), 30)


def panel(name, sky, look=(0, 0, .6), wide=6.4, **k):
    reset(sky); put("box", sky, (0, 0, -.05), (80, 80, .1), line=0)
    spider(core=True, yaw=.55, **k); return lambda: shoot(name, (-8, -7, 9.5), look, size=(900, 900), ortho=wide)


def sc_moves():
    go = panel("move-walk", "a9e0c4", feet=WALK, mood="calm"); dust((-2.6, -1.4, 0), 6, .5, s=.24)
    for k in range(2): nutling((-2.3 - k * .5, .7 + k * .8, 0), .5, .8)
    go()
    go = panel("move-pounce", CRATE, (.4, 0, .9), at=(.3, .2, .9), height=.95, pitch=-.15, feet=POUNCE, mood="fierce", burn=1.9)
    dust((-2.0, -1.2, 0), 8, .7, s=.34); go()
    go = panel("move-wind", "5b4bd6", (0, 0, .3), 7.4, height=.5, feet=WIND, mood="fierce", charge=1); go()
    go = panel("move-slam", CORAL, (.6, .3, .6), 7.2, height=.72, pitch=.16, feet={0: (.5, 0, 0), 5: (.5, 0, 0)}, mood="happy")
    f = V((2.5, 1.5, .06)); put("ring", "ffffff", f, (3.4, 3.4, .8), line=.03); put("ring", "ffffff", f, (2.1, 2.1, .8), line=.03)
    rubble(f, 16, 1.9, 2.0, ("ffffff", CRATE), 5, .34); go()


def yard(x=0):
    ground(-10, 26, -7, 7)
    for i in range(3):
        for j in range(4): crate((7 + i * 1.8, -3 + j * 2, 0), .85, .2 * i + j)
    wall(15, -7, 7, 5, gap=1.0); rubble((16, 1, 0), 20, 2.6, 2.4)
    clouds(14, (-30, 60, -45, 45), -16)
    for k in range(3): nutling((-2.2 - k * 1.2, -1.2 + .5 * (k % 2), 0), .1, 1)
    bolt((20, -4, 0)); roller((19.5, 3.5, 0))


def sc_cameras():
    reset(); yard(); spider((1.5, 0, 0), yaw=0, feet=WALK, mood="calm", core=True)
    p = math.radians(50); d = 15
    shoot("cam-behind", (1.5 + 4 - d * math.cos(p), 0, d * math.sin(p)), (5.5, 0, 0), 40, (1280, 720))
    reset(); yard(); spider((1.5, 0, 0), yaw=2.75, feet=WALK, mood="happy", core=True, flip=True)
    shoot("cam-face", (1.5 + 4 - d * math.cos(p), 0, d * math.sin(p)), (5.5, 0, 0), 40, (1280, 720))


def tower(at, tilt=0, bolts=True, h=7):
    b = Matrix.Translation(V(at)) @ Matrix.Rotation(tilt, 4, "X")
    for z in range(h):
        col = "f7f3e6" if z % 2 else CORAL
        put("box", col, (0, 0, .8 + z * 1.6), (3.0, 3.0, 1.5), None, b, line=.05)
    put("box", DARK, (0, 0, h * 1.6 + .25), (3.4, 3.4, .5), None, b, line=.05)
    if bolts:
        for y in (-1, 1): bolt((-1.75, y * 1.1, .7), ry(-math.pi / 2), 1.0, b)


def sc_fall():
    """The gap before and after its two bolts go."""
    for name, down in (("fall-before", False), ("fall-after", True)):
        reset(); ground(-9, 9, -8, 6); ground(-9, 9, 17, 27); clouds(16, (-40, 40, 0, 60), -14, 6)
        if down:
            b = Matrix.Translation(V((0, 5.2, .1))) @ Matrix.Rotation(-math.pi / 2, 4, "X")
            for z in range(8):
                put("box", "f7f3e6" if z % 2 else CORAL, ((.12 if z % 3 else -.1), 1.3 - .0 * z, .8 + z * 1.6), (3, 3, 1.5), rz(.03 * (z % 3 - 1)), b, line=.05)
            put("box", DARK, (0, 1.3, 13.1), (3.4, 3.4, .5), None, b, line=.05)
            rubble((0, 18.5, 0), 14, 3.4, .5, (CORAL, "f7f3e6"), 4, .5); dust((0, 18.6, 0), 12, 3.0, s=.7); dust((0, 5.4, 0), 9, 2.4, s=.5)
            spider((0, 11, 2.95), yaw=math.pi / 2, feet=WALK, mood="happy", core=True, line=.035)
            for k in range(4): nutling((.5 * (-1) ** k, 8.2 - k * 1.2, 2.95), math.pi / 2, 1.1)
            bolt((-3.4, 2.2, .2), rx(1.3)); bolt((3.6, 1.4, .2), rx(-1.2))
        else:
            b = Matrix.Translation(V((0, 3.6, 0)))
            for z in range(8): put("box", "f7f3e6" if z % 2 else CORAL, (0, 0, .8 + z * 1.6), (3, 3, 1.5), None, b, line=.05)
            put("box", DARK, (0, 0, 13.1), (3.4, 3.4, .5), None, b, line=.05)
            for x in (-1, 1): bolt((x * 1.0, -1.7, .8), rx(math.pi / 2), 1.05, b)
            spider((-2.4, -3.6, 0), yaw=.95, height=1.0, pitch=-.4, feet=REAR, mood="fierce", core=True, line=.035)
            for k in range(4): nutling((-4.6 - k * .9, -5.2 + .5 * (k % 2), 0), .6, 1.1)
        shoot(name, (0, -27, 28), (0, 6.5, 1.2), 34, (1200, 1000))


def course():
    """The first level: out along the front row, over the gap on a fallen tower, back along the
    row behind it, and up to the goal."""
    ground(-8, 10, -6, 6)
    for i in range(3):
        for j in range(3): crate((1 + i * 1.8, -2.6 + j * 2.2, 0), .95, .3 * i + j)
    wall(8.4, -6, 6, 5)
    for k in range(9): put("box", PLANK, (10.9 + k * 1.1, 0, -.12 - .5 * math.sin((k + .5) / 9 * math.pi)), (.98, 3.4, .2), line=.03)
    ground(20, 38, -8, 6)
    roller((25, -4, 0)); roller((28, 2, 0), spin=1); roller((24, 3.4, 0), spin=2)
    # The tower falls across the gap to the back row.
    ground(28, 42, 17, 31, top=0)
    tower((34, 3.6, 0), h=7)
    # The hanging crate on its crane.
    put("box", "7c86b8", (40.4, 29.5, 4), (1, 1, 8), line=.05); put("box", "7c86b8", (33.5, 29.5, 8), (15, .8, .8), line=.05)
    rod((28.5, 29.5, 7.6), (27.2, 26, 3.4), .1, DARK, line=0); crate((27.2, 26, 1.0), 2.4, .3, "35c9d6"); bolt((28.5, 29.5, 8.4))
    put("box", PLANK, (24.5, 24, .05), (7.6, 3.6, .3), ry(.0), line=.04)
    ground(2, 21, 18, 30)
    for i in range(4):
        for r in range(4 - i): crate((15, 21.4 + r * 1.3 + i * .65, i * 1.2), 1.18, 0, CRATE)
    roller((9, 20, 0)); roller((11, 27, 0), spin=2)
    for k in range(6): put("cyl", CYAN, (4.6 + 2.2 * math.cos(k * 1.047), 24 + 2.2 * math.sin(k * 1.047), 1.6), (.2, .2, 3.2), line=0, glow=True)
    put("cyl", CYAN, (4.6, 24, .06), (4.4, 4.4, .06), line=0, glow=True); put("nut", GOLD, (4.6, 24, 4.4), (2, 2, .6), rx(math.pi / 2) @ rz(.3), line=.05)
    for p in ((6, 5, 0), (22, -6.8, 0), (36.8, -6.6, 0), (40.5, 18.4, 0), (19.6, 28.6, 0)): nutling(p, -1.6, 1.5)
    spider((-3.5, 0, 0), yaw=0, feet=WALK, core=True, line=.035)
    for k in range(3): nutling((-6 - k * 0.9, .6 * (-1) ** k, 0), 0, 1.1)
    clouds(26, (-40, 80, -30, 90), -14, 4)


def sc_course():
    reset(); course()
    pins = {"1": (3, -2, 1), "2": (8.4, 0, 2.6), "3": (15.3, 0, 0), "4": (26, -1, 1.2), "5": (32.2, 2.5, 2), "6": (34, 12, 1.8),
            "7": (27.2, 26, 3.6), "8": (15, 23.5, 4.6), "9": (4.6, 24, 2.4)}
    shoot("course", (17, -48, 50), (17, 11.5, 0), 34, (1800, 1010), pins=pins)


def sc_phone():
    for name, size, d, f in (("phone-up", (780, 1688), 25, 6.6), ("phone-land", (1688, 780), 15, 3)):
        reset(); yard(); spider((1.5, .4, 0), yaw=.0, feet=WALK, mood="calm", core=True)
        p = math.radians(52)
        shoot(name, (1.5 + f - d * math.cos(p), 0, d * math.sin(p)), (1.5 + f, 0, 0), 40, size)


def sc_hexdrop():
    reset("5b4bd6"); q = random.Random(8); R = 1.55
    who = [((-4.5, 1.6), WHITE, CORAL, CYAN, CYAN), ((1.8, 5.2), CORAL, WHITE, "ffffff", CORAL),
           ((4.9, -2.6), CRATE, DARK, "ffffff", CRATE), ((-1.6, -5.4), "9b7bff", WHITE, "ffffff", "9b7bff")]
    for a in range(-6, 7):
        for b in range(-6, 7):
            if abs(a + b) > 6: continue
            x, y = R * 1.5 * a, R * math.sqrt(3) * (b + a / 2)
            hole = math.hypot(x - .6, y + .6) < 2.4 or (math.hypot(x - 7, y - 8) < 5)
            near = math.hypot(x - .6, y + .6) < 4.4 or q.random() < .08
            if hole:
                if q.random() < .7: put("hex", "f7f3e6", (x * 1.05, y * 1.05, -4 - q.random() * 5), (2 * R * .94, 2 * R * .94, .8), Euler((q.uniform(-.6, .6), q.uniform(-.6, .6), 0)).to_quaternion(), line=.05)
                continue
            put("hex", "ffb3a6" if near else ("f7f3e6" if (a - b) % 3 else "d8dcf4"), (x, y, -.45 - (.18 if near else 0)), (2 * R * .96, 2 * R * .96, .9), line=.05)
            if near:
                for k in range(3):
                    an = q.uniform(0, 6.28); rod((x, y, -.17), (x + math.cos(an) * 1.1, y + math.sin(an) * 1.1, -.17), .09, "161a2b", line=0)
    poses = [dict(feet=WALK, mood="fierce"), dict(feet=WIND, height=.5, charge=1, mood="fierce"), dict(feet=WALK, mood="wide"), dict(feet=REAR, pitch=-.45, height=1.05, mood="fierce")]
    for ((x, y), b, t, e, _), k in zip(who, poses):
        spider((x, y, 0), yaw=math.atan2(-y, -x), body=b, trim=t, eye=e, core=True, line=.04, **k)
    shoot("hexdrop", (0, -21, 27), (0, -.6, -.5), 36, (1600, 900))


def text(s, color, at, size, depth=.16, tilt=0, line=.06, turn=None):
    c = bpy.data.curves.new(s, "FONT"); c.body = s; c.size = size; c.extrude = depth; c.bevel_depth = .03 * size; c.bevel_resolution = 0
    c.align_x = "CENTER"; c.align_y = "CENTER"; c.shear = .16; c.space_character = 1.16
    p = os.environ.get("LETTERS"); c.font = bpy.data.fonts.load(p) if p else c.font
    o = bpy.data.objects.new(s, c); bpy.context.scene.collection.objects.link(o)
    o.matrix_world = Matrix.LocRotScale(V(at), turn or (rx(math.pi / 2 - .1) @ rz(tilt)), V((1, 1, 1)))
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    m = bpy.data.objects.new(s, me); m.matrix_world = o.matrix_world; bpy.context.scene.collection.objects.link(m)
    bpy.data.objects.remove(o); me.materials.clear(); me.materials.append(toon(color)); me.materials.append(ink())
    k = m.modifiers.new("ink", "SOLIDIFY"); k.thickness = line; k.offset = 1; k.use_flip_normals = True; k.material_offset = 1; k.use_rim = False
    return m


def sc_cast():
    """Who and what else is in the game: a freed nutling, a gold bolt, a roller."""
    reset("6fc3ff"); put("box", "a9e0c4", (0, 0, -.05), (60, 60, .1), line=0)
    for k in range(3): nutling((.4 * k, 2.6 - 1.0 * k + .4, 0), -.25 + .2 * k, 1.3)
    bolt((0, -1.2, .5), ry(.35) @ rx(.15), 1.25); roller((.2, -3.4, 0), .8, .9)
    shoot("cast", (11, -.8, 5.4), (0, -.4, .6), 22, (1500, 720))


def front_sun():
    bpy.data.objects["sun"].rotation_euler = V((.35, -1, .75)).to_track_quat("Z", "Y").to_euler()


def sc_letters():
    reset("6fc3ff"); front_sun()
    up = rx(math.pi / 2 - .1)
    put("nut", WHITE, (-5.5, 0, 1.22), (1.85, 1.85, .6), up @ rz(.52), line=.06)
    put("cyl", CYAN, (-5.5, .05, 1.22), (.74, .74, .5), up, line=.05, glow=True)
    text("BLITER", WHITE, (-.95, 0, 1.25), 1.8); text("HEX", CYAN, (4.75, -.1, 1.25), 1.8)
    shoot("logo", (0, -13, 2.2), (.25, 0, 1.2), 18, (2000, 560))
    reset("ff6b6b"); front_sun()
    text("SMASH!", GOLD, (0, 0, 1.2), 2.2, .25, .08, .08)
    rubble((0, .9, -1.0), 34, 5.6, 4.6, (CRATE, "ffffff", "5b4bd6"), 11, .42)
    shoot("smash", (0, -13, 1.6), (0, 0, 1.25), 24, (1200, 600))


if __name__ == "__main__":
    for n in (WANT or ["shell", "moves", "cameras", "fall", "course", "phone", "hexdrop", "cast", "letters"]):
        globals()["sc_" + n]()
