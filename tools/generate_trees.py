#!/usr/bin/env python3
"""The trees of Open Populous, modelled by this script: no image inputs or third-party geometry.

One set of four for each of our landscapes (`game_core::landscape`). The look is the artwork project's Universe A
("Vegetation" in its README), as if pressed out of clay: its round bushy trees in the meadow and its flat-topped umbrella
trees in the desert. It has no other: the palms, the jungle's tall trees, the conifers and the burnt trees are our guess.
Python 3 standard library; writes one self-contained glTF 2.0 binary a tree, `HEIGHT` units tall, its foot at the
origin, flat shaded, coloured by vertex. Code: AGPL-3.0-or-later; generated artwork: CC0-1.0.
"""

import argparse
import json
import math
from pathlib import Path
import random
import struct

from generate_buildings import add, cross, dot, mul, same_glb, sub, unit

# `nature::MODEL_HEIGHT`.
HEIGHT = 7.0
LANDSCAPES = ("Meadow", "Jungle", "Desert", "Snow", "Highland", "Lava")
NAMES = tuple(f"{landscape}_{i}" for landscape in LANDSCAPES for i in range(1, 5))

# Leaves: light, middle, dark. Bark: light, dark.
LEAVES = {
    "Meadow": ("6b9d4b", "4f8a3c", "35602f"),
    "Jungle": ("58a044", "2f7a3d", "1b4d30"),
    "Desert": ("a3a657", "7f8a42", "565f31"),
    "Snow": ("5b8f78", "3b6b5b", "24443f"),
    "Highland": ("5b8f63", "3f7350", "264b38"),
    "Lava": ("9c5232", "6a3326", "38201e"),
}
BARK = {"Desert": ("8a6444", "5e3f2a"), "Lava": ("453a38", "1f1a1b")}
SNOW = "e9f0f6"


def linear(hex_colour):
    srgb = [int(hex_colour[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return tuple(v / 12.92 if v <= .04045 else ((v + .055) / 1.055)**2.4 for v in srgb)


def mix(a, b, t):
    t = min(1, max(0, t))
    return tuple(x + (y - x) * t for x, y in zip(a, b))


def sphere(rounds=2):
    """The triangles of a ball of radius 1: an icosahedron, each face split in four `rounds` times."""
    g = (1 + math.sqrt(5)) / 2
    p = [unit(v) for v in ((-1, g, 0), (1, g, 0), (-1, -g, 0), (1, -g, 0), (0, -1, g), (0, 1, g),
                           (0, -1, -g), (0, 1, -g), (g, 0, -1), (g, 0, 1), (-g, 0, -1), (-g, 0, 1))]
    faces = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6),
             (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7),
             (9, 8, 1)]
    triangles = [tuple(p[i] for i in f) for f in faces]
    for _ in range(rounds):
        split = []
        for a, b, c in triangles:
            ab, bc, ca = (unit(mul(add(u, v), .5)) for u, v in ((a, b), (b, c), (c, a)))
            split += [(a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca)]
        triangles = split
    return triangles


class Tree:
    def __init__(self, seed, landscape):
        self.rng = random.Random(seed)
        self.leaves = [linear(c) for c in LEAVES[landscape]]
        self.bark = [linear(c) for c in BARK.get(landscape, ("6b4630", "4a2a18"))]
        self.triangles = []

    def triangle(self, points, colour, inside):
        n = cross(sub(points[1], points[0]), sub(points[2], points[0]))
        if dot(n, n) < 1e-10:
            return
        if dot(n, sub(points[0], inside)) < 0:
            points = (points[0], points[2], points[1])
            n = mul(n, -1)
        self.triangles.append((points, unit(n), colour))

    def limb(self, path, sides=7, flare=0):
        """A bent, tapering branch through the points (x, y, z, radius); `flare`: roots spreading at its foot."""
        rings = []
        for k, (x, y, z, r) in enumerate(path):
            before, after = path[max(0, k - 1)], path[min(len(path) - 1, k + 1)]
            along = unit(sub(after[:3], before[:3]))
            u = unit(cross(along, (0, 0, 1) if abs(along[2]) < .9 else (1, 0, 0)))
            v = cross(along, u)
            ring = []
            for i in range(sides):
                a = i * math.tau / sides
                out = r * (1 + (flare * (i % 2) if k == 0 else 0) + .1 * (self.rng.random() - .5))
                ring.append(add((x, y, z), add(mul(u, out * math.cos(a)), mul(v, out * math.sin(a)))))
            rings.append(ring)
        light, dark = self.bark
        for k in range(len(rings) - 1):
            centre = mul(add(path[k][:3], path[k + 1][:3]), .5)
            for i in range(sides):
                j = (i + 1) % sides
                colour = mix(dark, light, self.rng.random() * .8 + .2 * (i % 2))
                self.triangle((rings[k][i], rings[k][j], rings[k + 1][j]), colour, centre)
                self.triangle((rings[k][i], rings[k + 1][j], rings[k + 1][i]), colour, centre)

    def crown(self, blobs, rounds=2):
        """Lumps of leaves (centre, radii), pressed together: what is inside another lump is left out."""
        light, leaf, dark = self.leaves
        low = min(c[1] - r[1] for c, r in blobs)
        high = max(c[1] + r[1] for c, r in blobs)
        shapes = []
        for c, r in blobs:
            # Dents as of thumbs in clay, the same for every triangle around a point.
            dents = {}
            def at(p):
                key = tuple(round(x, 5) for x in p)
                if key not in dents:
                    dents[key] = 1 + .16 * (self.rng.random() - .5)
                return tuple(x + y * z * dents[key] for x, y, z in zip(c, p, r))
            shapes.append([tuple(at(p) for p in t) for t in sphere(rounds)])
        for k, ((c, _), triangles) in enumerate(zip(blobs, shapes)):
            for t in triangles:
                hidden = any(j != k and all(sum(((x - y) / (z * .9))**2 for x, y, z in zip(p, o, s)) < 1 for p in t)
                             for j, (o, s) in enumerate(blobs))
                if hidden:
                    continue
                middle = mul(add(add(t[0], t[1]), t[2]), 1 / 3)
                up = unit(cross(sub(t[1], t[0]), sub(t[2], t[0])))[1]
                up = abs(up) if middle[1] > c[1] else -abs(up)
                lit = .55 * (middle[1] - low) / (high - low) + .25 * up + .2 * self.rng.random()
                self.triangle(t, mix(dark, leaf, lit * 2.2) if lit < .45 else mix(leaf, light, (lit - .45) * 1.7), c)

    def scaled(self):
        """Its triangles standing on the ground, `HEIGHT` tall."""
        top = max(p[1] for t, _, _ in self.triangles for p in t)
        return [(tuple(mul(p, HEIGHT / top) for p in t), n, c) for t, n, c in self.triangles]


def round_tree(tree):
    """A stout forked trunk under a few round lumps."""
    rng = tree.rng
    lean = rng.uniform(-.25, .25)
    fork = (lean, 2.5 + rng.uniform(-.2, .3), rng.uniform(-.2, .2))
    tree.limb([(0, -.15, 0, .62), (lean * .3, .7, 0, .4), (*fork, .34)], 8, .45)
    turn, count = rng.uniform(0, 360), rng.choice((3, 4, 4))
    blobs = [((fork[0] * 1.2, 5.3, fork[2]), (1.75, 1.5, 1.7))]
    for k in range(count):
        a = math.radians(turn + 360 * k / count + rng.uniform(-18, 18))
        out, r = rng.uniform(1.45, 1.85), rng.uniform(1.05, 1.4)
        c = (fork[0] + out * math.cos(a), rng.uniform(3.9, 4.7), fork[2] + out * math.sin(a))
        blobs.append((c, (r, r * .85, r)))
        tree.limb([(*fork, .26), (fork[0] + out * .55 * math.cos(a), fork[1] + .65, fork[2] + out * .55 * math.sin(a), .2),
                   (c[0], c[1] - .2, c[2], .13)], 6)
    tree.limb([(*fork, .28), (fork[0] * 1.2, 5, fork[2], .16)], 6)
    tree.crown(blobs)


def umbrella_tree(tree):
    """A trunk spreading like a hand under wide flat pads of leaves."""
    rng = tree.rng
    bend = rng.uniform(-.5, .5)
    fork = (bend, 2.7 + rng.uniform(-.3, .3), rng.uniform(-.25, .25))
    tree.limb([(0, -.15, 0, .52), (-bend * .4, .9, 0, .33), (*fork, .27)], 8, .45)
    turn, count = rng.uniform(0, 360), rng.choice((4, 5))
    blobs = [((fork[0], 5.15, fork[2]), (1.9, .62, 1.8))]
    for k in range(count):
        a = math.radians(turn + 360 * k / count + rng.uniform(-14, 14))
        out, r = rng.uniform(1.8, 2.2), rng.uniform(1.1, 1.4)
        c = (fork[0] + out * math.cos(a), rng.uniform(4.3, 4.8), fork[2] + out * math.sin(a))
        blobs.append((c, (r, .48, r)))
        tree.limb([(*fork, .22), (fork[0] + out * .5 * math.cos(a), fork[1] + .95, fork[2] + out * .5 * math.sin(a), .16),
                   (c[0], c[1] - .1, c[2], .1)], 6)
    tree.limb([(*fork, .22), (fork[0], 4.9, fork[2], .13)], 6)
    tree.crown(blobs)


def palm_tree(tree):
    """A bare bent trunk, its long leaves falling all round from the top."""
    rng = tree.rng
    a, lean = rng.uniform(0, math.tau), rng.uniform(.5, 1.1)
    at = lambda t: (lean * t * t * math.cos(a), 5.2 * t, lean * t * t * math.sin(a))
    tree.limb([(0, -.15, 0, .42)] + [(*at(t), .27 - .1 * t) for t in (.12, .3, .5, .7, .88, 1)], 8, .35)
    light, leaf, dark = tree.leaves
    top, turn, count = at(1), rng.uniform(0, 1), rng.choice((9, 10, 11))
    for k in range(count):
        b = (k + turn) * math.tau / count + rng.uniform(-.12, .12)
        length, rise = rng.uniform(2.3, 2.8), rng.uniform(.7, 1.5) if k % 2 else rng.uniform(.1, .6)
        along, aside = (math.cos(b), 0, math.sin(b)), (-math.sin(b), 0, math.cos(b))
        ribs = []
        for i, wide in enumerate((.1, .42, .5, .4, .05)):
            t = i / 4
            mid = add(add(top, mul(along, length * t)), (0, rise * 2.2 * t - (rise + 1.5) * 1.6 * t * t, 0))
            droop = (0, -.45 * wide, 0)
            ribs.append((mid, add(add(mid, mul(aside, wide)), droop), add(add(mid, mul(aside, -wide)), droop)))
        for i, (p, q) in enumerate(zip(ribs, ribs[1:])):
            for side in (1, 2):
                shade = rng.random() * .4 + .15 * i
                for points in ((p[0], q[0], q[side]), (p[0], q[side], p[side])):
                    middle = mul(add(add(*points[:2]), points[2]), 1 / 3)
                    # Seen from above and from below.
                    tree.triangle(points, mix(leaf, light, shade), sub(middle, (0, 1, 0)))
                    tree.triangle(points, mix(dark, leaf, shade), add(middle, (0, 1, 0)))
    nuts = [(add(top, (.24 * math.cos(x), -.18, .24 * math.sin(x))), (.19, .2, .19)) for x in (a, a + 2.1, a + 4.2)]
    leaves, tree.leaves = tree.leaves, [tree.bark[0], tree.bark[0], tree.bark[1]]
    tree.crown(nuts, 1)
    tree.leaves = leaves


def tall_tree(tree):
    """A high trunk on spread roots, two floors of leaves."""
    rng = tree.rng
    bend = rng.uniform(-.35, .35)
    fork = (bend, 4.3, rng.uniform(-.2, .2))
    tree.limb([(0, -.15, 0, .7), (0, .6, 0, .36), (bend * .3, 2.4, 0, .28), (*fork, .24)], 8, .7)
    blobs = [((fork[0], 6.1, fork[2]), (1.5, .85, 1.45))]
    turn, count = rng.uniform(0, 360), rng.choice((4, 5))
    for k in range(count):
        a = math.radians(turn + 360 * k / count + rng.uniform(-15, 15))
        out, r = rng.uniform(1.25, 1.6), rng.uniform(.95, 1.2)
        c = (fork[0] + out * math.cos(a), rng.uniform(4.9, 5.5), fork[2] + out * math.sin(a))
        blobs.append((c, (r, r * .6, r)))
        tree.limb([(*fork, .2), (c[0], c[1] - .1, c[2], .1)], 6)
    a = math.radians(turn + 100)
    low = (1.05 * math.cos(a), rng.uniform(2.9, 3.3), 1.05 * math.sin(a))
    blobs.append((low, (.75, .45, .75)))
    tree.limb([(bend * .3, 2.3, 0, .18), (low[0], low[1] - .1, low[2], .09)], 6)
    tree.limb([(*fork, .2), (fork[0], 5.7, fork[2], .1)], 6)
    tree.crown(blobs)


def burnt_tree(tree):
    """A charred trunk and its bare branches, a few leaves left."""
    rng = tree.rng
    bend = rng.uniform(-.5, .5)
    fork = (bend, 2.9 + rng.uniform(-.3, .3), rng.uniform(-.3, .3))
    tree.limb([(0, -.15, 0, .6), (-bend * .4, 1, 0, .38), (*fork, .3)], 7, .55)
    turn, count = rng.uniform(0, 360), rng.choice((4, 5))
    tips = []
    for k in range(count):
        a = math.radians(turn + 360 * k / count + rng.uniform(-20, 20))
        along = lambda t, high: (fork[0] + t * math.cos(a), high, fork[2] + t * math.sin(a))
        elbow, end = along(rng.uniform(.7, 1), fork[1] + rng.uniform(.9, 1.3)), along(rng.uniform(1.3, 2), rng.uniform(5.3, 7))
        tree.limb([(*fork, .24), (*elbow, .17), (*end, .04)], 6)
        twig = add(elbow, (rng.uniform(-.9, .9), rng.uniform(.5, 1.1), rng.uniform(-.9, .9)))
        tree.limb([(*elbow, .12), (*twig, .03)], 5)
        tips.append(twig if k % 2 else mul(add(elbow, end), .5))
    for tip in tips[:rng.choice((3, 4))]:
        # A ragged tuft: a few small lumps pressed together.
        lumps = [(add(tip, [rng.uniform(-.45, .45), rng.uniform(-.2, .25), rng.uniform(-.45, .45)]),
                  (rng.uniform(.3, .55), rng.uniform(.16, .28), rng.uniform(.3, .55))) for _ in range(4)]
        tree.crown(lumps, 1)


def pine_tree(tree, snow=False):
    """Skirts of needles over each other on a straight trunk, snow lying on them if `snow`."""
    rng = tree.rng
    tree.limb([(0, -.15, 0, .5), (0, .6, 0, .32), (0, 2, 0, .28)], 8, .4)
    light, leaf, dark = tree.leaves
    white = linear(SNOW)
    tiers, sides = rng.choice((4, 5)), 12
    wide, foot = rng.uniform(1.75, 2.15), 1.15
    for k in range(tiers):
        t = k / tiers
        lo = foot + (HEIGHT - foot) * t * .94
        hi = min(HEIGHT, lo + (HEIGHT - foot) / tiers * 1.55) if k < tiers - 1 else HEIGHT
        r, turn = wide * (1 - t * .8), rng.uniform(0, 1)
        hem = []
        for i in range(sides):
            a = (i + turn) * math.tau / sides
            tooth = (1.0 if i % 2 else .84) + .08 * (rng.random() - .5)
            hem.append((r * tooth * math.cos(a), lo - (.22 if i % 2 else -.06) * (1 - t * .5), r * tooth * math.sin(a)))
        tip, under, inside = (0, hi, 0), (0, lo + .35, 0), (0, (lo + hi) / 2 - .3, 0)
        waist = [(p[0] * .5, lo + (hi - lo) * .42, p[2] * .5) for p in hem]
        for i in range(sides):
            j, shade = (i + 1) % sides, rng.random() * .35
            tree.triangle((hem[i], hem[j], waist[j]), mix(dark, leaf, .55 + shade), inside)
            lying = snow and rng.random() < .55
            tree.triangle((hem[i], waist[j], waist[i]), mix(white, light, shade * .6) if lying
                          else mix(dark, leaf, .6 + shade), inside)
            upper = mix(white, light, shade * .5) if snow else mix(leaf, light, .15 + shade * 1.5)
            tree.triangle((waist[i], waist[j], tip), upper, inside)
            tree.triangle((hem[i], hem[j], under), dark, (0, HEIGHT * 2, 0))


def make(name):
    landscape, number = name.split("_")
    tree = Tree(f"{name} of clay", landscape)
    first = int(number) % 2
    {
        "Meadow": round_tree,
        "Jungle": tall_tree if first else palm_tree,
        "Desert": umbrella_tree if first else palm_tree,
        "Snow": lambda t: pine_tree(t, snow=True),
        "Highland": pine_tree,
        "Lava": burnt_tree,
    }[landscape](tree)
    return tree.scaled()


def glb(triangles):
    columns = ([p for t, _, _ in triangles for p in t], [n for _, n, _ in triangles for _ in range(3)],
               [c for _, _, c in triangles for _ in range(3)])
    data = b"".join(struct.pack("<3f", *v) for column in columns for v in column)
    size = len(columns[0]) * 12
    accessor = lambda i: {"bufferView": i, "componentType": 5126, "count": len(columns[i]), "type": "VEC3"}
    accessors = [accessor(i) for i in range(3)]
    accessors[0]["min"] = [min(p[k] for p in columns[0]) for k in range(3)]
    accessors[0]["max"] = [max(p[k] for p in columns[0]) for k in range(3)]
    doc = {
        "asset": {"version": "2.0", "generator": "Open Populous generate_trees.py", "copyright": "CC0-1.0"},
        "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": "Tree", "mesh": 0}],
        "meshes": [{"name": "Tree", "primitives": [
            {"attributes": {"POSITION": 0, "NORMAL": 1, "COLOR_0": 2}, "mode": 4, "material": 0}]}],
        "materials": [{"name": "Clay", "pbrMetallicRoughness": {"metallicFactor": 0, "roughnessFactor": .95}}],
        "accessors": accessors,
        "bufferViews": [{"buffer": 0, "byteOffset": i * size, "byteLength": size, "target": 34962} for i in range(3)],
        "buffers": [{"byteLength": len(data)}],
    }
    text = json.dumps(doc, separators=(",", ":"), sort_keys=True).encode()
    text += b" " * (-len(text) % 4)
    return (struct.pack("<IIIII", 0x46546c67, 2, 28 + len(text) + len(data), len(text), 0x4e4f534a) + text
            + struct.pack("<II", len(data), 0x004e4942) + data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if a checked-in tree differs (floats within 1e-5)")
    parser.add_argument("--out", type=Path, default=Path(__file__).resolve().parents[1] / "assets/3d/nature")
    args = parser.parse_args()
    for name in NAMES:
        content, path = glb(make(name)), args.out / f"{name}.glb"
        if args.check:
            if not path.exists() or not same_glb(path.read_bytes(), content):
                raise SystemExit(f"Out of date: {path}")
        else:
            args.out.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)
        print(f"{name}: {len(content):,} bytes")


if __name__ == "__main__":
    main()
