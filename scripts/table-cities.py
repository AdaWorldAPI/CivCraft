#!/usr/bin/env python3
"""Models the cities of the browser table and renders them as one sheet.

    pip install bpy pillow      # Blender as a library
    python3 scripts/table-cities.py [OUT.webp] [STYLE SIZE]

A row for each culture group, a column for each size, and a last row with a village and a mine. The camera is that of data/tilesets: a
tile is twice as wide as high, and the sun stands at the upper left. A cell is 192 by 160 in
tile pixels, rendered twice as large, and the middle of the tile is at (96, 104).
"""
import math, random, sys, tempfile, os
import bpy
from PIL import Image

CELL, MIDDLE, SCALE = (192, 160), 104, 2
STYLES = ["american", "european", "mediterranean", "mideast", "asian", "things"]
R2 = math.sqrt(2)


# ---- materials -------------------------------------------------------------------------------
def material(name, a, b, grain=14, rough=.85, courses=0, bump=.25, metal=0):
    """Between two colours by noise, a little different for each building, with courses by height."""
    m = bpy.data.materials.new(name); m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links; p = n["Principled BSDF"]
    p.inputs["Roughness"].default_value = rough; p.inputs["Metallic"].default_value = metal
    geo = n.new("ShaderNodeNewGeometry"); noise = n.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = grain; noise.inputs["Detail"].default_value = 6
    l.new(geo.outputs["Position"], noise.inputs["Vector"])
    ramp = n.new("ShaderNodeValToRGB"); ramp.color_ramp.elements[0].position = .3; ramp.color_ramp.elements[1].position = .7
    ramp.color_ramp.elements[0].color = (*a, 1); ramp.color_ramp.elements[1].color = (*b, 1)
    l.new(noise.outputs["Fac"], ramp.inputs["Fac"])
    hue = n.new("ShaderNodeHueSaturation"); span = n.new("ShaderNodeMapRange")
    span.inputs["To Min"].default_value = .78; span.inputs["To Max"].default_value = 1.18
    l.new(geo.outputs["Random Per Island"], span.inputs["Value"]); l.new(span.outputs["Result"], hue.inputs["Value"])
    l.new(ramp.outputs["Color"], hue.inputs["Color"]); last, height = hue.outputs["Color"], noise.outputs["Fac"]
    if courses:
        wave = n.new("ShaderNodeTexWave"); wave.bands_direction = "Z"; wave.inputs["Scale"].default_value = courses
        wave.inputs["Distortion"].default_value = .6; l.new(geo.outputs["Position"], wave.inputs["Vector"])
        mix = n.new("ShaderNodeMix"); mix.data_type = "RGBA"; mix.blend_type = "MULTIPLY"; mix.inputs["Factor"].default_value = .3
        l.new(last, mix.inputs["A"]); l.new(wave.outputs["Color"], mix.inputs["B"]); last, height = mix.outputs["Result"], wave.outputs["Fac"]
    b_ = n.new("ShaderNodeBump"); b_.inputs["Strength"].default_value = bump; b_.inputs["Distance"].default_value = .01
    l.new(height, b_.inputs["Height"]); l.new(b_.outputs["Normal"], p.inputs["Normal"]); l.new(last, p.inputs["Base Color"])
    return m


def ground(radius, a, b):
    """Trodden earth and paving that runs out into the grass."""
    m = material("ground", a, b, grain=9, bump=.1); n, l = m.node_tree.nodes, m.node_tree.links; p = n["Principled BSDF"]
    geo = n.new("ShaderNodeNewGeometry"); far = n.new("ShaderNodeVectorMath"); far.operation = "LENGTH"
    noise = n.new("ShaderNodeTexNoise"); noise.inputs["Scale"].default_value = 7; noise.inputs["Detail"].default_value = 5
    add = n.new("ShaderNodeMath"); add.operation = "ADD"; fade = n.new("ShaderNodeMapRange")
    l.new(geo.outputs["Position"], far.inputs[0]); l.new(geo.outputs["Position"], noise.inputs["Vector"])
    l.new(far.outputs["Value"], add.inputs[0]); l.new(noise.outputs["Fac"], add.inputs[1]); l.new(add.outputs[0], fade.inputs["Value"])
    for name, v in [("From Min", radius + .42), ("From Max", radius + .74), ("To Min", .92), ("To Max", 0)]: fade.inputs[name].default_value = v
    l.new(fade.outputs["Result"], p.inputs["Alpha"])
    return m


COLORS = dict(
    marble=dict(a=(.70, .66, .57), b=(.93, .90, .82), grain=10, rough=.5, bump=.08),
    plaster=dict(a=(.66, .56, .41), b=(.86, .78, .62)), lime=dict(a=(.74, .70, .60), b=(.90, .87, .78)),
    terracotta=dict(a=(.40, .10, .035), b=(.64, .22, .08), courses=62, bump=.7),
    stone=dict(a=(.26, .25, .22), b=(.47, .44, .38), courses=34, bump=.35), rock=dict(a=(.17, .16, .14), b=(.46, .43, .38), grain=24, bump=1), slate=dict(a=(.07, .09, .12), b=(.17, .20, .24), courses=62, bump=.7),
    thatch=dict(a=(.30, .19, .07), b=(.52, .37, .15), grain=40, courses=18, bump=.9), wood=dict(a=(.10, .055, .025), b=(.20, .11, .05)),
    mud=dict(a=(.47, .30, .15), b=(.68, .48, .28)), jade=dict(a=(.03, .15, .12), b=(.07, .27, .20), courses=62, bump=.7),
    red=dict(a=(.33, .03, .015), b=(.50, .07, .03)), gold=dict(a=(.75, .42, .07), b=(.95, .62, .16), metal=.75, rough=.32, bump=.05),
    turquoise=dict(a=(.02, .24, .30), b=(.06, .42, .46), rough=.35), dark=dict(a=(.015, .012, .01), b=(.03, .025, .02)),
    leaf=dict(a=(.02, .055, .01), b=(.09, .16, .025), grain=45, bump=1), cypress=dict(a=(.01, .035, .012), b=(.035, .085, .025), grain=50, bump=1),
    water=dict(a=(.03, .18, .26), b=(.05, .28, .36), rough=.1))


# ---- shapes ----------------------------------------------------------------------------------
class Kit:
    """Collects faces by material. `push` turns and moves what is built next."""
    def __init__(self): self.parts, self.x, self.y, self.t = {}, 0, 0, 0
    def push(self, x, y, t=0): self.x, self.y, self.t = x, y, t
    def add(self, mat, verts, faces):
        v, f = self.parts.setdefault(mat, ([], [])); c, s, k = math.cos(self.t), math.sin(self.t), len(v)
        v.extend((self.x + a * c - b * s, self.y + a * s + b * c, z) for a, b, z in verts); f.extend(tuple(i + k for i in q) for q in faces)
    def box(self, mat, x, y, z, w, d, h, top=1.0):
        a, b, u, v = w / 2, d / 2, w / 2 * top, d / 2 * top
        self.add(mat, [(x-a, y-b, z), (x+a, y-b, z), (x+a, y+b, z), (x-a, y+b, z), (x-u, y-v, z+h), (x+u, y-v, z+h), (x+u, y+v, z+h), (x-u, y+v, z+h)],
                 [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)])
    def gable(self, mat, x, y, z, w, d, h, ends=None, over=.012):
        """A roof along x; `ends` is what its two triangles are made of."""
        a, b = w / 2 + over, d / 2 + over; v = [(x-a, y-b, z), (x+a, y-b, z), (x+a, y+b, z), (x-a, y+b, z), (x-a, y, z+h), (x+a, y, z+h)]
        self.add(mat, v, [(0, 1, 5, 4), (2, 3, 4, 5), (3, 2, 1, 0)]); self.add(ends or mat, [v[i] for i in (0, 3, 4, 1, 2, 5)], [(0, 2, 1), (3, 4, 5)])
    def hip(self, mat, x, y, z, w, d, h, over=.014):
        a, b = w / 2 + over, d / 2 + over; r = max(0, a - b); q = max(0, b - a)
        self.add(mat, [(x-a, y-b, z), (x+a, y-b, z), (x+a, y+b, z), (x-a, y+b, z), (x-r, y-q, z+h), (x+r, y-q, z+h), (x+r, y+q, z+h), (x-r, y+q, z+h)],
                 [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (4, 5, 6, 7), (3, 2, 1, 0)])
    def lathe(self, mat, x, y, profile, n=14):
        v = [(x + r * math.cos(i * math.tau / n), y + r * math.sin(i * math.tau / n), z) for r, z in profile for i in range(n)]
        f = [(k*n+i, k*n+(i+1) % n, (k+1)*n+(i+1) % n, (k+1)*n+i) for k in range(len(profile)-1) for i in range(n)]
        self.add(mat, v, f + [tuple(range((len(profile)-1)*n, len(profile)*n))])
    def column(self, mat, x, y, z, r, h): self.lathe(mat, x, y, [(r * 1.5, z), (r * 1.5, z + h * .05), (r, z + h * .06), (r * .85, z + h * .92), (r * 1.5, z + h * .95), (r * 1.5, z + h)], 9)
    def dome(self, mat, x, y, z, r, h=None, point=0): h = h or r; self.lathe(mat, x, y, [(r * math.cos(a) + .0005, z + h * math.sin(a) + point * (i / 8) ** 5) for i in range(9) for a in [i * math.pi / 16]], 20)
    def swoop(self, mat, x, y, z, w, d, h, over=.035):
        """An eastern roof: steep at the top, flat at the eaves, its corners turned up."""
        rings = [(over, .0), (over * .35, .10), (-w * .16, .38), (-w * .36, 1)]; v = []
        for o, k in rings:
            a, b = max(.004, w / 2 + o), max(.004, d / 2 + o); lift = .022 if k == 0 else 0
            v += [(x + p * a, y + q * b, z + k * h + (lift if p and q else 0)) for p, q in [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)]]
        self.add(mat, v, [(k*8+i, k*8+(i+1) % 8, (k+1)*8+(i+1) % 8, (k+1)*8+i) for k in range(3) for i in range(8)] + [tuple(range(24, 32)), tuple(range(7, -1, -1))])
    def windows(self, w, d, z, h, n=2, mat="dark"):
        for i in range(n):
            o = (i + .5) / n - .5
            for s in (-1, 1): self.box(mat, o * w, s * d / 2, z, w * .12, .006, h); self.box(mat, s * w / 2, o * d, z, .006, d * .12, h)


# ---- buildings: each stands around (0, 0) of the kit --------------------------------------------
def temple(k, w, d, h, roof="terracotta", stone="marble"):
    for i in range(3): k.box(stone, 0, 0, i * .012, w + .07 - i * .022, d + .07 - i * .022, .012)
    k.box("plaster", 0, 0, .036, w * .68, d * .58, h); nx, ny = max(4, round(w / .05)), max(3, round(d / .05))
    for i in range(nx):
        for s in (-1, 1): k.column(stone, (i / (nx-1) - .5) * w * .94, s * d * .46, .036, .0095, h)
    for j in range(1, ny - 1):
        for s in (-1, 1): k.column(stone, s * w * .47, (j / (ny-1) - .5) * d * .92, .036, .0095, h)
    k.box(stone, 0, 0, .036 + h, w * 1.02, d * 1.04, .022); k.gable(roof, 0, 0, .058 + h, w * 1.02, d * 1.04, d * .26, stone)
def villa(k, r, w, d, h, wall="lime", roof="terracotta"):
    k.box(wall, 0, 0, 0, w, d, h); k.windows(w, d, h * .5, h * .26, r.choice([2, 3])); (k.hip if r.random() < .45 else k.gable)(roof, 0, 0, h, w, d, d * .3, *([wall] if False else []))
    if r.random() < .5: a = r.choice([-1, 1]); k.box(wall, a * w * .5, 0, 0, w * .5, d * .7, h * .6); k.hip(roof, a * w * .5, 0, h * .6, w * .5, d * .7, d * .2)
def arena(k, ra, h):
    n = 22; k.lathe("marble", 0, 0, [(ra, 0), (ra, h), (ra * .9, h), (ra * .56, h * .22), (.001, h * .2)], 40); k.lathe("plaster", 0, 0, [(ra * .55, h * .225), (.001, h * .226)], 30)
    for row in (.12, .55):
        for i in range(n):
            t = i * math.tau / n; old = (k.x, k.y, k.t); k.push(old[0] + ra * math.cos(t), old[1] + ra * math.sin(t), t); k.box("dark", 0, 0, h * row, .008, ra * .15, h * .28); k.push(*old)
def rotunda(k, ra, h):
    k.lathe("marble", 0, 0, [(ra * 1.25, 0), (ra * 1.25, .02), (ra, .021), (ra, h), (ra * 1.06, h + .005), (ra * 1.06, h + .022)], 28); k.dome("gold", 0, 0, h + .02, ra * .95, ra * .72)
    for i in range(12): t = i * math.tau / 12; k.column("marble", ra * 1.14 * math.cos(t), ra * 1.14 * math.sin(t), .02, .009, h - .02)
def aqueduct(k, length, h):
    n = round(length / .075)
    for i in range(n + 1): k.box("plaster", (i / n - .5) * length, 0, 0, .022, .032, h)
    k.box("plaster", 0, 0, h * .8, length + .02, .034, h * .2); k.box("water", 0, 0, h, length, .014, .003)
def timber(k, r, w, d, h, roof=None):
    roof = roof or r.choice(["slate", "terracotta", "thatch"]); k.box("stone", 0, 0, 0, w, d, h * .3); k.box("lime", 0, 0, h * .3, w, d, h * .7)
    for i in range(4):
        for s in (-1, 1): k.box("wood", (i / 3 - .5) * w, s * d / 2, h * .3, .009, .007, h * .7); k.box("wood", s * w / 2, (i / 3 - .5) * d, h * .3, .007, .009, h * .7)
    k.windows(w, d, h * .55, h * .22); k.gable(roof, 0, 0, h, w, d, d * .72, "lime", .016); k.box("stone", w * .25, d * .18, h, .026, .026, d * .72)
def church(k, s, roof="slate"):
    k.box("stone", 0, 0, 0, .30*s, .13*s, .16*s); k.gable(roof, 0, 0, .16*s, .30*s, .13*s, .11*s, "stone"); k.box("stone", 0, 0, 0, .12*s, .25*s, .15*s)
    k.push(k.x, k.y, k.t + math.pi / 2); k.gable(roof, 0, 0, .15*s, .25*s, .12*s, .10*s, "stone"); k.push(k.x, k.y, k.t - math.pi / 2)
    k.box("stone", -.19*s, 0, 0, .10*s, .10*s, .30*s); k.hip(roof, -.19*s, 0, .30*s, .10*s, .10*s, .24*s); k.windows(.30*s, .13*s, .06*s, .07*s, 4)
def tower(k, ra, h, roof="slate", wall="stone"): k.lathe(wall, 0, 0, [(ra * 1.1, 0), (ra, .03), (ra, h), (ra * 1.18, h + .008), (ra * 1.18, h + .03)], 16); k.lathe(roof, 0, 0, [(ra * 1.25, h + .03), (.001, h + .03 + ra * 2.6)], 16)
def castle(k, s):
    k.box("stone", 0, 0, 0, .24*s, .20*s, .24*s); x, y, t = k.x, k.y, k.t; c, q = math.cos(t), math.sin(t)
    for i in range(7):
        for a in (-1, 1): k.box("stone", (i / 6 - .5) * .23*s, a * .095*s, .24*s, .018*s, .014*s, .022*s)
    for a in (-1, 1):
        for b in (-1, 1): u, v = a * .12*s, b * .10*s; k.push(x + u*c - v*q, y + u*q + v*c, t); tower(k, .036*s, .29*s)
    k.push(x, y, t)
def hall(k, r, w, d, h, roof="slate"):
    k.box("stone", 0, 0, 0, w * 1.12, d * 1.12, .016); k.box("lime", 0, 0, .016, w, d, h); nx = 4
    for i in range(nx):
        for s in (-1, 1): k.box("red", (i / (nx-1) - .5) * w, s * d / 2, .016, .011, .009, h)
    k.windows(w, d, .016 + h * .25, h * .5); k.swoop(roof, 0, 0, .016 + h, w, d, d * .46)
def pagoda(k, tiers, w, h, roof="jade"):
    k.box("stone", 0, 0, 0, w * 1.5, w * 1.5, .022); z = .022
    for i in range(tiers):
        u = w * (1 - .12 * i); k.box("red", 0, 0, z, u * .78, u * .78, h); k.windows(u * .78, u * .78, z + h * .2, h * .6, 3); k.swoop(roof, 0, 0, z + h * .82, u * .8, u * .8, h * .55, .045); z += h * 1.12
    k.lathe("gold", 0, 0, [(.008, z), (.011, z + .02), (.003, z + .03), (.001, z + .075)], 8)
def adobe(k, r, w, d, h, wall="mud"):
    k.box(wall, 0, 0, 0, w, d, h, .96); k.box("dark", 0, 0, h, w * .8, d * .8, .001); k.box(wall, 0, 0, h, w * .97, d * .97, .012); k.box("plaster", 0, 0, h + .012, w * .84, d * .84, .002); k.windows(w * .97, d * .97, h * .5, h * .25)
    if r.random() < .5: k.box(wall, w * .15, 0, h, w * .5, d * .6, h * .55, .96); k.windows(w * .5, d * .6, h * 1.1, h * .2, 1)
def mosque(k, s):
    k.box("lime", 0, 0, 0, .25*s, .25*s, .12*s); k.windows(.25*s, .25*s, .03*s, .06*s, 4); k.lathe("lime", 0, 0, [(.095*s, .12*s), (.095*s, .16*s)], 20); k.dome("turquoise", 0, 0, .16*s, .10*s, .10*s, .03*s)
    k.lathe("gold", 0, 0, [(.006, .28*s), (.008, .30*s), (.001, .34*s)], 8)
    for a, b in [(-1, -1), (1, -1), (1, 1), (-1, 1)]:
        u, v = a * .135*s, b * .135*s; k.lathe("lime", u, v, [(.018*s, 0), (.014*s, .27*s), (.024*s, .275*s), (.024*s, .29*s), (.012*s, .291*s), (.012*s, .33*s)], 10); k.dome("turquoise", u, v, .33*s, .014*s, .02*s, .012*s)
def pyramid(k, s, steps=5):
    for i in range(steps): w = s * (1 - i * .165); k.box("plaster", 0, 0, i * s * .105, w, w, s * .105, .95); k.box("red", 0, 0, i * s * .105 + s * .09, w * .965, w * .965, s * .008)
    z = steps * s * .105
    for t in (0, 1):
        for a in (-1, 1):
            for i in range(steps * 3): o = a * s * (.5 - i * .0825 / 3 + .01); k.box("stone", 0 if t else o, o if t else 0, 0, s * (.2 if t else .06), s * (.06 if t else .2), s * .105 * (i + 1) / 3)
    k.box("lime", 0, 0, z, s * .24, s * .2, s * .13); k.windows(s * .24, s * .2, z, s * .09, 1); k.box("red", 0, 0, z + s * .13, s * .27, s * .23, s * .05, .8)
def ziggurat(k, s):
    for i, mat in enumerate(["mud", "mud", "plaster"]): w = s * (1 - i * .25); k.box(mat, 0, 0, i * s * .17, w, w * .86, s * .17, .93); k.windows(w * .95, w * .82, i * s * .17 + s * .04, s * .08, 6)
    for i in range(9): k.box("plaster", 0, -s * (.72 - i * .035), 0, s * .17, s * .06, s * .0378 * (i + 1))
    k.box("turquoise", 0, 0, s * .51, s * .30, s * .26, s * .13, .95); k.box("gold", 0, 0, s * .64, s * .32, s * .28, s * .025)
def obelisk(k, h): k.box("plaster", 0, 0, 0, .07, .07, .02); k.box("lime", 0, 0, .02, .036, .036, h, .6); k.box("gold", 0, 0, .02 + h, .022, .022, .03, .05)
def hut(k, r, ra, h): k.lathe("mud", 0, 0, [(ra, 0), (ra, h)], 12); k.box("dark", ra * .98 * math.cos(-.8), ra * .98 * math.sin(-.8), 0, .02, .02, h * .8); k.lathe("thatch", 0, 0, [(ra * 1.35, h * .85), (ra * .8, h * 1.55), (.004, h * 2.3)], 14)
def cypress(k, r, h): k.lathe("cypress", 0, 0, [(.006, 0), (h * .13, h * .15), (h * .15, h * .35), (h * .09, h * .75), (.001, h)], 8)
def tree(k, r, s):
    k.box("wood", 0, 0, 0, .008, .008, s * .5)
    for _ in range(4): a, b = r.uniform(-.35, .35) * s, r.uniform(-.35, .35) * s; z, q = s * r.uniform(.45, .8), s * r.uniform(.3, .42); k.lathe("leaf", a, b, [(.001 + q * math.sin(i * math.pi / 5), z - q * math.cos(i * math.pi / 5)) for i in range(6)], 8)
def palm(k, r, h):
    k.lathe("wood", 0, 0, [(.008, 0), (.005, h)], 6)
    for i in range(8):
        t = i * math.tau / 8 + r.random() * .4; c, s, q = math.cos(t), math.sin(t), h * .55; w = .014
        v = [(0, 0, h), (c*q*.5 - s*w, s*q*.5 + c*w, h + .022), (c*q*.5 + s*w, s*q*.5 - c*w, h + .022), (c*q, s*q, h - .03)]; k.add("leaf", v, [(0, 2, 3, 1)])


# ---- cities ------------------------------------------------------------------------------------
def city(k, style, size, r):
    """Landmarks first, then houses in what is left of the circle, then trees."""
    reach = [.30, .43, .56][size]; taken = []
    def put(x, y, room, build, *a, turn=None):
        taken.append((x, y, room)); k.push(x, y, r.choice([0, math.pi / 2]) + r.uniform(-.06, .06) if turn is None else turn); build(k, *a)
    # The camera looks from (+x, -y) ... so what is high stands towards (-x, +y).
    q = math.pi / 2
    marks = {
        "mediterranean": [[(-.05, .05, .15, temple, .21, .14, .085, "terracotta")],
                          [(-.13, .13, .20, temple, .28, .18, .11, "terracotta"), (.17, .10, .12, rotunda, .075, .10)],
                          [(-.20, .20, .24, temple, .34, .22, .14, "terracotta"), (.20, .20, .17, arena, .165, .115), (-.20, -.17, .13, rotunda, .09, .125), (.16, -.16, .14, temple, .20, .13, .085, "terracotta")]],
        "european": [[(-.05, .05, .15, church, .75)], [(-.14, .14, .20, church, 1.0), (.18, .16, .09, tower, .04, .17)], [(-.20, .20, .24, castle, 1.25), (.14, .08, .21, church, 1.15), (-.22, -.20, .09, tower, .045, .20)]],
        "asian": [[(-.06, .06, .12, pagoda, 2, .13, .07)], [(-.14, .14, .16, pagoda, 4, .16, .072), (.16, .12, .15, hall, r, .22, .14, .08, "jade")],
                  [(-.20, .20, .19, pagoda, 5, .20, .082), (.13, .17, .20, hall, r, .30, .19, .11, "jade"), (.28, -.14, .12, pagoda, 3, .12, .06), (-.16, -.14, .16, hall, r, .24, .15, .09, "jade")]],
        "mideast": [[(-.05, .05, .15, ziggurat, .22)], [(-.12, .13, .22, ziggurat, .33), (.16, .05, .05, obelisk, .20)], [(-.18, .18, .26, mosque, 1.3), (.22, .16, .17, ziggurat, .26), (.10, -.06, .05, obelisk, .22)]],
        "american": [[(-.05, .05, .15, pyramid, .22, 4)], [(-.12, .12, .21, pyramid, .33, 5)], [(-.19, .19, .27, pyramid, .44, 6), (.22, .17, .15, pyramid, .24, 4), (-.18, -.22, .13, pyramid, .19, 3)]]}[style][size]
    for x, y, room, build, *a in marks: put(x, y, room, build, *a, turn=r.choice([0, q]) if style != "mediterranean" else 0)
    if style == "mediterranean" and size == 2: put(.02, .50, .02, aqueduct, .62, .12, turn=0)
    homes = {"mediterranean": lambda k, w, d: villa(k, r, w, d, r.uniform(.055, .095), r.choice(["lime", "plaster", "marble"])),
             "european": lambda k, w, d: timber(k, r, w, d, r.uniform(.07, .10)),
             "asian": lambda k, w, d: hall(k, r, w, d, r.uniform(.05, .07), r.choice(["slate", "slate", "terracotta"])),
             "mideast": lambda k, w, d: adobe(k, r, w, d, r.uniform(.05, .09), r.choice(["mud", "mud", "plaster"])),
             "american": lambda k, w, d: hut(k, r, w * .42, r.uniform(.045, .06)) if r.random() < .55 else adobe(k, r, w, d, r.uniform(.05, .07), "plaster")}[style]
    for _ in range(4000):
        a, e = r.random() * math.tau, reach * math.sqrt(r.random()); x, y, w = e * math.cos(a), e * math.sin(a), r.uniform(.085, .135); room = w * .60
        if all(math.hypot(x - u, y - v) > room + s for u, v, s in taken): put(x, y, room, homes, w, w * r.uniform(.68, .85))
    green = {"mediterranean": lambda k: cypress(k, r, r.uniform(.09, .15)) if r.random() < .65 else tree(k, r, .06), "mideast": lambda k: palm(k, r, r.uniform(.09, .13)), "american": lambda k: palm(k, r, .1) if r.random() < .4 else tree(k, r, .07)}.get(style, lambda k: tree(k, r, r.uniform(.055, .085)))
    for _ in range(500):
        a, e = r.random() * math.tau, reach * r.uniform(.35, 1.14); x, y = e * math.cos(a), e * math.sin(a)
        if all(math.hypot(x - u, y - v) > s + .016 for u, v, s in taken) and len([1 for t in taken if t[2] == .03]) < 9 + 9 * size: put(x, y, .03, green)
    return reach


def village(k, r):
    for x, y, s in [(-.13, .09, 1.1), (.10, .13, .9), (.13, -.10, 1), (-.10, -.14, .8)]: k.push(x, y, r.random() * 6); hut(k, r, .062 * s, .062 * s)
    k.push(0, 0); k.lathe("stone", 0, 0, [(.035, 0), (.035, .014), (.02, .015)], 9); k.lathe("gold", 0, 0, [(.016, .012), (.012, .035), (.001, .06)], 7)
    for x, y in [(-.24, -.02), (.02, .25), (.25, .03)]: k.push(x, y); tree(k, r, .09)
    return .20
def mine(k, r):
    for x, y, a, h in [(-.07, .08, .17, .17), (.06, .13, .12, .12), (-.15, -.03, .10, .10), (.10, .05, .08, .07)]:
        k.push(x, y, r.random() * 6); k.lathe("rock", 0, 0, [(a, 0), (a * .86, h * .45), (a * .55, h * .8), (a * .2, h)], 7)
    k.push(.03, -.045, 0); k.box("dark", 0, 0, 0, .10, .09, .09)
    for a in (-1, 1): k.box("wood", a * .052, -.045, 0, .016, .02, .10)
    k.box("wood", 0, -.047, .095, .145, .026, .018)
    for a in (-1, 1): k.box("slate", a * .02, -.13, 0, .006, .18, .006)
    k.box("wood", 0, -.15, .012, .06, .075, .035, 1.15); k.box("dark", 0, -.15, .047, .058, .07, .004); k.lathe("gold", 0, -.15, [(.026, .045), (.018, .062), (.001, .07)], 7)
    return .16


def render(style, size, path, samples=64):
    bpy.ops.wm.read_factory_settings(use_empty=True); scene = bpy.context.scene; r = random.Random(f"{style}{size}"); k = Kit(); reach = (village, mine)[size](k, r) if style == "things" else city(k, style, size, r)
    def mesh(name, v, f, mat): m = bpy.data.meshes.new(name); m.from_pydata(v, [], f); m.materials.append(mat); o = bpy.data.objects.new(name, m); scene.collection.objects.link(o); return o
    for name, (v, f) in k.parts.items(): mesh(name, v, f, material(name, **COLORS[name]))
    e = 2.5; flat = [(-e, -e, 0), (e, -e, 0), (e, e, 0), (-e, e, 0)]
    earth = {"mediterranean": ((.34, .27, .17), (.55, .47, .34)), "mideast": ((.42, .28, .14), (.60, .44, .25))}.get(style, ((.17, .12, .06), (.34, .26, .15)))
    g = .9; mesh("ground", [(-g, -g, .001), (g, -g, .001), (g, g, .001), (-g, g, .001)], [(0, 1, 2, 3)], ground(reach, *earth))
    mesh("shadow", flat, [(0, 1, 2, 3)], material("plain", (.3, .3, .3), (.3, .3, .3))).is_shadow_catcher = True
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam")); scene.collection.objects.link(cam); scene.camera = cam
    cam.data.type = "ORTHO"; cam.data.ortho_scale = max(CELL) / 128 * R2; cam.rotation_euler = (math.radians(60), 0, math.radians(45)); far = 8
    cam.location = (far * math.cos(math.radians(30)) * math.sin(math.radians(45)), -far * math.cos(math.radians(30)) * math.cos(math.radians(45)), far * .5)
    cam.data.shift_y = (MIDDLE - CELL[1] / 2) / max(CELL)
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN")); scene.collection.objects.link(sun); sun.data.energy = 3.7; sun.data.angle = .03; sun.data.color = (1, .93, .80)
    sun.rotation_euler = (math.radians(50), 0, math.radians(-62)) # from the left of the picture, a little from behind the eye
    world = bpy.data.worlds.new("sky"); scene.world = world; world.use_nodes = True; world.node_tree.nodes["Background"].inputs[0].default_value = (.50, .62, .85, 1); world.node_tree.nodes["Background"].inputs[1].default_value = .75
    s = scene; s.render.engine = "CYCLES"; s.cycles.samples = samples; s.cycles.use_denoising = True; s.cycles.seed = 1; s.render.film_transparent = True
    s.render.resolution_x, s.render.resolution_y = CELL[0] * SCALE, CELL[1] * SCALE; s.render.image_settings.file_format = "PNG"; s.render.image_settings.color_mode = "RGBA"
    s.view_settings.view_transform = "Standard"; s.render.filepath = path; bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "../services/table/art/cities.webp")
    if len(sys.argv) > 3: render(sys.argv[2], int(sys.argv[3]), out); sys.exit()
    sheet = Image.new("RGBA", (CELL[0] * SCALE * 3, CELL[1] * SCALE * len(STYLES)))
    with tempfile.TemporaryDirectory() as tmp:
        for row, style in enumerate(STYLES):
            for size in range(2 if style == "things" else 3): p = os.path.join(tmp, "city.png"); render(style, size, p); sheet.paste(Image.open(p), (size * CELL[0] * SCALE, row * CELL[1] * SCALE))
    sheet.save(out, quality=88, method=6, alpha_quality=92)
