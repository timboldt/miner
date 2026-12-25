#!/usr/bin/env python3
"""Draws all of the pictures except for a few tiles: see assets/image_credits.txt.

Usage: ./scripts/make-art.py    (Standard library only. Same output every time.)

Everything is drawn as 32x32 pixel art and then doubled, to match the rest of the 64x64 tiles.
"""

import math
import random
import struct
import zlib
from pathlib import Path

ASSETS = Path(__file__).resolve().parent.parent / "assets"
N = 32  # Pixels per tile, before doubling.
CLEAR = (0, 0, 0, 0)

# Slots in the tileset. See SpriteIndex in src/constants.rs.
TUNNEL, DIRT, SOFT_ROCK, ROCK, WATER, BORDER, SKY = 0, 1, 2, 3, 7, 8, 9
PLATINUM, GRASS, GROUND = 10, 6, (25, 35)
LADDER, CRACKS, WATER_FRAMES, SILVER, GOLD, GEM = 11, 12, (13, 14, 15, 16), 17, 18, 19
TOWER = ((20, 21), (30, 31))
UNUSED = (22, 23, 24, 33, 34)


# --- PNG files: 8-bit RGBA, as rows of pixels. ---


def read_png(path):
    data = path.read_bytes()
    pos, idat = 8, b""
    while pos < len(data):
        size, kind = struct.unpack(">I4s", data[pos : pos + 8])
        body = data[pos + 8 : pos + 8 + size]
        if kind == b"IHDR":
            w, h, depth, color, _, _, interlace = struct.unpack(">IIBBBBB", body)
            assert (depth, color, interlace) == (8, 6, 0), "expected plain 8-bit RGBA"
        elif kind == b"IDAT":
            idat += body
        pos += size + 12
    raw, stride, prev, rows = zlib.decompress(idat), w * 4, bytearray(w * 4), []
    for y in range(h):
        start = y * (stride + 1)
        kind, line = raw[start], bytearray(raw[start + 1 : start + 1 + stride])
        for i in range(stride):
            a = line[i - 4] if i >= 4 else 0
            b = prev[i]
            c = prev[i - 4] if i >= 4 else 0
            if kind == 1:
                line[i] = (line[i] + a) & 255
            elif kind == 2:
                line[i] = (line[i] + b) & 255
            elif kind == 3:
                line[i] = (line[i] + (a + b) // 2) & 255
            elif kind == 4:
                pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                best = a if pa <= pb and pa <= pc else b if pb <= pc else c
                line[i] = (line[i] + best) & 255
        rows.append([tuple(line[i : i + 4]) for i in range(0, stride, 4)])
        prev = line
    return rows


def write_png(path, rows):
    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    raw = b"".join(b"\0" + bytes(v for px in row for v in px) for row in rows)
    head = struct.pack(">IIBBBBB", len(rows[0]), len(rows), 8, 6, 0, 0, 0)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")
    )


def put_tile(sheet, slot, tile, columns):
    """Copies a 32x32 tile into a slot of a sheet, doubling it."""
    ox, oy = slot % columns * N * 2, slot // columns * N * 2
    for y in range(N * 2):
        for x in range(N * 2):
            sheet[oy + y][ox + x] = tile[y // 2][x // 2]


def double(picture):
    return [[px for px in row for _ in range(2)] for row in picture for _ in range(2)]


def get_tile(sheet, slot, columns):
    ox, oy = slot % columns * N * 2, slot // columns * N * 2
    return [[sheet[oy + y * 2][ox + x * 2] for x in range(N)] for y in range(N)]


# --- Drawing. ---


def shade(color, k):
    return tuple(max(0, min(255, round(v * k))) for v in color[:3]) + (255,)


def segment_distance(px, py, ax, ay, bx, by):
    dx, dy = bx - ax, by - ay
    t = ((px - ax) * dx + (py - ay) * dy) / ((dx * dx + dy * dy) or 1)
    t = max(0, min(1, t))
    return math.hypot(px - ax - t * dx, py - ay - t * dy)


def line(tile, a, b, color, width=1.0):
    for y in range(len(tile)):
        for x in range(len(tile[0])):
            if segment_distance(x + 0.5, y + 0.5, *a, *b) <= width / 2 + 0.05:
                tile[y][x] = color


def rect(tile, x0, y0, x1, y1, color):
    for y in range(y0, y1 + 1):
        for x in range(x0, x1 + 1):
            tile[y][x] = color


def rock_pocket(dirt, rng):
    """Dirt with a rough hollow of dark rock in the middle, for the treasure to sit in."""
    tile = [row[:] for row in dirt]
    bumps = [rng.uniform(-1.3, 1.3) for _ in range(12)]
    for y in range(N):
        for x in range(N):
            dx, dy = x - 15.5, y - 15.5
            a = (math.atan2(dy, dx) / math.tau % 1) * 12
            i = int(a)
            edge = 12.7 + bumps[i % 12] * (1 - a + i) + bumps[(i + 1) % 12] * (a - i)
            r = math.hypot(dx, dy)
            if r < edge:
                # Darkest at the top left, where the rim casts its shadow.
                k = 0.82 + 0.16 * (dx + dy) / 24 + rng.uniform(-0.07, 0.07)
                tile[y][x] = shade((104, 82, 62), k * (0.62 if r > edge - 1.6 else 1))
            elif r < edge + 1.3 and dx + dy > 0:
                tile[y][x] = shade(tile[y][x], 1.16)
    return tile


def nugget(tile, cx, cy, rx, ry, ramp, rng):
    """A lumpy lump of metal, lit from the top left. The ramp goes from dark to light."""
    p1, p2 = rng.uniform(0, 6), rng.uniform(0, 6)
    inside = {}
    for y in range(N):
        for x in range(N):
            dx, dy = (x + 0.5 - cx) / rx, (y + 0.5 - cy) / ry
            a = math.atan2(dy, dx)
            r = math.hypot(dx, dy) / (1 + 0.10 * math.sin(3 * a + p1) + 0.07 * math.sin(5 * a + p2))
            if r < 1:
                nz = math.sqrt(1 - r * r)
                # Dents, so that it isn't a ball.
                dent = 0.16 * math.sin(x * 1.1 + p1) * math.sin(y * 1.3 + p2)
                inside[x, y] = 0.55 * nz - 0.52 * dx - 0.62 * dy + dent
    for (x, y), light in inside.items():
        edge = any((x + i, y + j) not in inside for i, j in ((1, 0), (-1, 0), (0, 1), (0, -1)))
        level = int((light + 0.55) / 1.6 * (len(ramp) - 1)) + 1
        tile[y][x] = ramp[0] if edge and light < 0.55 else ramp[max(1, min(len(ramp) - 1, level))]


def glint(tile, x, y, size=1):
    white = (255, 255, 255, 255)
    tile[y][x] = white
    for i in range(1, size + 1):
        for j, k in ((i, 0), (-i, 0), (0, i), (0, -i)):
            r, g, b, _ = tile[y + k][x + j]
            tile[y + k][x + j] = tuple((v + 255 * 2) // 3 for v in (r, g, b)) + (255,)


def ramp(*colors):
    return [tuple(bytes.fromhex(c)) + (255,) for c in colors]


def silver(dirt):
    rng = random.Random(3)
    tile = rock_pocket(dirt, rng)
    metal = ramp("2b323c", "4d5866", "7c8a99", "a9b7c4", "d3dde5", "f7fbff")
    for lump in ((11, 12, 5.0, 4.2), (20.5, 13, 4.2, 5.0), (14.5, 21, 5.6, 4.0), (22.5, 21.5, 2.7, 2.4)):
        nugget(tile, *lump, metal, rng)
    glint(tile, 9, 10)
    glint(tile, 19, 10)
    return tile


def gold(dirt):
    rng = random.Random(8)
    tile = rock_pocket(dirt, rng)
    metal = ramp("4a2905", "8f540a", "c98a12", "efb81f", "ffdc4a", "fff6ad")
    for lump in ((21.5, 11.5, 4.0, 3.6), (9.5, 20.5, 3.4, 3.2), (14.5, 14, 6.8, 5.6), (20, 21, 5.0, 4.2)):
        nugget(tile, *lump, metal, rng)
    glint(tile, 11, 11, 2)
    glint(tile, 18, 19)
    return tile


def gem(dirt):
    tile = rock_pocket(dirt, random.Random(5))
    # A cut stone, seen from the side: a flat top, a wide girdle, and a point at the bottom.
    top, girdle, point = 8, 13, 25
    t = [(10.5, top), (14, top), (18, top), (21.5, top)]
    g = [(6, girdle), (12, girdle), (20, girdle), (26, girdle)]
    p = (16, point)
    faces = [
        ((t[0], g[0], g[1]), "ff9cc4"),
        ((t[0], t[1], g[1]), "ffc9de"),
        ((t[1], g[1], g[2]), "ff7fb2"),
        ((t[1], t[2], g[2]), "ffb0d0"),
        ((t[2], t[3], g[2]), "f0559a"),
        ((t[3], g[2], g[3]), "c22c74"),
        ((g[0], g[1], p), "f2589a"),
        ((g[1], g[2], p), "d93482"),
        ((g[2], g[3], p), "8f1552"),
    ]
    inside = set()
    for (a, b, c), color in faces:
        for y in range(N):
            for x in range(N):
                q = (x + 0.5, y + 0.5)
                s = [(v[0] - u[0]) * (q[1] - u[1]) - (v[1] - u[1]) * (q[0] - u[0]) for u, v in ((a, b), (b, c), (c, a))]
                if min(s) >= -0.01 or max(s) <= 0.01:
                    tile[y][x] = ramp(color)[0]
                    inside.add((x, y))
    outline(tile, inside, ramp("3d0a26")[0])
    glint(tile, 11, 10, 2)
    glint(tile, 21, 15)
    return tile


def outline(tile, inside, color):
    for x, y in inside:
        for i, j in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            q = (x + i, y + j)
            if q not in inside and 0 <= q[0] < len(tile[0]) and 0 <= q[1] < len(tile):
                tile[q[1]][q[0]] = color


def cracks():
    """Jagged dark lines spreading from the middle, to lay over a tile that is breaking."""
    rng = random.Random(4)
    tile = [[CLEAR] * N for _ in range(N)]
    for i in range(7):
        angle, x, y = i / 7 * math.tau + rng.uniform(-0.3, 0.3), 16.0, 16.0
        for step in range(4):
            bend = angle + rng.uniform(-0.75, 0.75)
            nx, ny = x + 4.6 * math.cos(bend), y + 4.6 * math.sin(bend)
            line(tile, (x, y), (nx, ny), (38, 24, 14, 235), 1.7 if step < 2 else 1.0)
            x, y = nx, ny
    return tile


# --- Scenery. ---

INK = ramp("22160f")[0]
TIMBER = ramp("3b2413", "6b4423", "94622f", "bd8747")  # Dark to light.
IRON = ramp("2a2f36", "56606b", "8794a0", "c3ced6")


def canvas(w, h):
    return [[CLEAR] * w for _ in range(h)]


def tunnel(dirt):
    """What is left after digging: the same dirt, further back and in the shade."""
    return [[tuple(round(v * k) for v, k in zip(px, (0.50, 0.47, 0.52))) + (255,) for px in row] for row in dirt]


def soft_rock(rock):
    """The same stones as the next harder rock, but sandy, so that they look like rock and not dirt."""
    return [[tuple(min(255, round(v * k + 22)) for v, k in zip(px, (1.28, 1.08, 0.80))) + (255,) for px in row] for row in rock]


def bedrock():
    """Big dark slabs. The pattern wraps around, so that the tiles join up."""
    rng = random.Random(11)
    slabs = [(rng.uniform(0, N), rng.uniform(0, N), rng.uniform(0.85, 1.15)) for _ in range(7)]
    tile = canvas(N, N)
    for y in range(N):
        for x in range(N):
            near = []
            for sx, sy, tone in slabs:
                dx = (x - sx + N / 2) % N - N / 2
                dy = (y - sy + N / 2) % N - N / 2
                near.append((math.hypot(dx, dy * 1.3), dx + dy, tone))
            near.sort()
            (d1, lean, tone), (d2, _, _) = near[:2]
            k = tone * (1 - lean / 60) * rng.uniform(0.95, 1.05)
            if d2 - d1 < 1.3:
                k = 0.55
            elif d2 - d1 < 2.8 and lean < 0:
                k *= 1.2
            tile[y][x] = shade((54, 55, 60), k)
    return tile


def ripple(water, phase):
    """Sways the water a little. A phase of 0 to 1 is a full cycle."""

    def sway(i):
        return round(1.3 * math.sin(math.tau * (i / N + phase)))

    return [[water[(y + sway(x)) % N][(x + sway(y + N // 4)) % N] for x in range(N)] for y in range(N)]


def sky():
    """Three tiles high, paler towards the horizon."""
    top, bottom, bands = (62, 146, 224), (150, 210, 246), 12
    rows = []
    for y in range(N * 3):
        k = (y * bands // (N * 3)) / (bands - 1)
        rows.append([tuple(round(a + (b - a) * k) for a, b in zip(top, bottom)) + (255,)] * N)
    return rows


CLOUD_WIDTH, CLOUD_HEIGHT = 56, 20


def cloud(puffs):
    """Puffs are (x, y, radius). The bottom is flat."""
    t = canvas(CLOUD_WIDTH, CLOUD_HEIGHT)
    white, pale, shadow = ramp("ffffff", "e6f2fb", "c3dcef")
    for y in range(CLOUD_HEIGHT - 2):
        for x in range(CLOUD_WIDTH):
            depth = max(r - math.hypot(x + 0.5 - cx, y + 0.5 - cy) for cx, cy, r in puffs)
            if depth > 0:
                t[y][x] = shadow if y >= CLOUD_HEIGHT - 5 else pale if y >= CLOUD_HEIGHT - 8 else white
    return t


CLOUDS = (
    ((10, 15, 6), (20, 11, 8), (32, 9, 9), (43, 13, 7), (49, 16, 5)),
    ((14, 15, 5), (23, 12, 7), (33, 14, 6), (40, 16, 4)),
    ((8, 16, 5), (17, 13, 6), (27, 14, 5), (37, 10, 8), (47, 15, 6)),
)


def ladder(background):
    tile = [row[:] for row in background]
    dark, low, mid, light = TIMBER
    for y in range(3, N, 8):
        # Shadow on the wall behind, then the rung.
        rect(tile, 6, y + 3, 25, y + 3, shade(background[y][8], 0.6))
        rect(tile, 5, y, 26, y, light)
        rect(tile, 5, y + 1, 26, y + 1, mid)
        rect(tile, 5, y + 2, 26, y + 2, dark)
    for x in (3, 25):
        rect(tile, x, 0, x, N - 1, light)
        rect(tile, x + 1, 0, x + 1, N - 1, mid)
        rect(tile, x + 2, 0, x + 2, N - 1, low)
        rect(tile, x + 3, 0, x + 3, N - 1, dark)
        for y in range(3, N, 8):
            rect(tile, x + 1, y + 1, x + 1, y + 1, IRON[3])  # Nail.
    return tile


def beam(tile, a, b, width=3.0):
    """A timber with a dark edge and a lit upper left side."""
    line(tile, a, b, INK, width + 2)
    line(tile, a, b, TIMBER[1], width)
    line(tile, (a[0] - 0.6, a[1] - 0.4), (b[0] - 0.6, b[1] - 0.4), TIMBER[2], width - 1.4)


def tower():
    """The headframe: 2x2 tiles. The elevator comes up in the left half."""
    t = canvas(N * 2, N * 2)
    # The winding house, with the rope going in through the roof.
    line(t, (26, 5), (51, 42), IRON[1], 1.2)
    rect(t, 39, 44, 61, 63, INK)
    for y in range(45, 63):
        rect(t, 40, y, 60, y, TIMBER[0] if y % 4 == 0 else TIMBER[1])
    rect(t, 40, 45, 41, 62, TIMBER[2])
    rect(t, 36, 40, 63, 44, INK)
    rect(t, 37, 41, 62, 41, IRON[3])
    rect(t, 37, 42, 62, 43, IRON[1])
    for x in range(39, 62, 4):
        rect(t, x, 42, x, 43, IRON[0])
    rect(t, 45, 49, 55, 57, INK)
    rect(t, 46, 50, 54, 56, ramp("ffd877")[0])
    rect(t, 46, 50, 54, 51, ramp("fff0b8")[0])
    rect(t, 50, 50, 50, 56, INK)
    # The frame, with a brace to hold it up against the pull of the rope.
    beam(t, (29, 13), (39, 61))
    beam(t, (29.5, 15), (29.5, 63))
    beam(t, (2.5, 15), (2.5, 63))
    beam(t, (3, 27), (12, 15), 1.6)
    beam(t, (29, 27), (20, 15), 1.6)
    beam(t, (1.5, 14), (33, 14), 3.4)
    for x in (3, 29):
        rect(t, x, 14, x, 14, IRON[3])
    # The wheel. Its left edge is right above the middle of the shaft.
    cx, cy = 23, 8
    for y in range(17):
        for x in range(cx - 9, cx + 9):
            r = math.hypot(x + 0.5 - cx, y + 0.5 - cy)
            if r < 7.8:
                t[y][x] = INK if r > 6.9 else IRON[2] if r > 5.4 else INK if r > 4.6 else t[y][x]
    for i in range(3):
        a = i * math.pi / 3
        dx, dy = 5 * math.cos(a), 5 * math.sin(a)
        line(t, (cx - dx, cy - dy), (cx + dx, cy + dy), IRON[1], 1.2)
    line(t, (cx - 5, cy - 4), (cx - 2, cy - 6), IRON[3], 1.0)
    rect(t, cx - 1, cy - 1, cx, cy, IRON[3])
    return t


CAR_HEIGHT = 40


def car_back():
    """Behind the miner. The car's floor is at the bottom, and the roof is above the tile."""
    t = canvas(N, CAR_HEIGHT)
    for y in range(9, 37):
        for x in range(3, 29):
            t[y][x] = (24, 22, 26, 120)
    for y in (18, 27):
        rect(t, 3, y, 28, y, IRON[0])
    for x in (9, 22):
        rect(t, x, 9, x, 36, IRON[0])
    return t


def car_front():
    red, red_light, red_dark = ramp("b8402c", "e2714f", "7a2419")
    t = canvas(N, CAR_HEIGHT)
    # Hanger and roof.
    line(t, (16, 1), (7, 6), IRON[1], 1.4)
    line(t, (16, 1), (25, 6), IRON[1], 1.4)
    rect(t, 14, 0, 17, 2, IRON[2])
    rect(t, 2, 5, 29, 8, red)
    rect(t, 2, 5, 29, 5, red_light)
    rect(t, 2, 8, 29, 8, red_dark)
    # Corner posts and floor.
    for x in (2, 27):
        rect(t, x, 9, x + 2, 36, IRON[1])
        rect(t, x, 9, x, 36, IRON[3])
        rect(t, x + 2, 9, x + 2, 36, IRON[0])
    rect(t, 2, 36, 29, 38, red)
    rect(t, 2, 36, 29, 36, red_light)
    rect(t, 2, 38, 29, 38, red_dark)
    # A low gate.
    rect(t, 5, 28, 26, 28, IRON[3])
    for x in range(7, 27, 4):
        rect(t, x, 29, x, 35, IRON[2])
    inside = {(x, y) for y in range(CAR_HEIGHT) for x in range(N) if t[y][x][3]}
    outline(t, inside, INK)
    return t


LETTERS = {
    "B": ("11110", "10001", "10001", "11110", "10001", "10001", "11110"),
    "A": ("01110", "10001", "10001", "11111", "10001", "10001", "10001"),
    "N": ("10001", "11001", "11001", "10101", "10011", "10011", "10001"),
    "S": ("01111", "10000", "10000", "01110", "00001", "00001", "11110"),
    "T": ("11111", "00100", "00100", "00100", "00100", "00100", "00100"),
    "O": ("01110", "10001", "10001", "10001", "10001", "10001", "01110"),
    "R": ("11110", "10001", "10001", "11110", "10100", "10010", "10001"),
    "E": ("11111", "10000", "10000", "11110", "10000", "10000", "11111"),
    "K": ("10001", "10010", "10100", "11000", "10100", "10010", "10001"),
}


def letters(t, x, y, word, spacing, color, light=None):
    for i, letter in enumerate(word):
        for dy, row in enumerate(LETTERS[letter]):
            for dx, bit in enumerate(row):
                if bit == "1":
                    t[y + dy][x + i * spacing + dx] = light if light and dy < 3 else color


def bank():
    """3x2 tiles. The player walks up to it from either side."""
    w = N * 3
    t = canvas(w, N * 2)
    stone_dark, stone_low, stone, stone_light = ramp("7d705c", "b3a387", "d8c9a8", "f3e9cf")
    brick_dark, brick, brick_light = ramp("7c3527", "a34a35", "bb6047")
    green_dark, green, green_light = ramp("16402f", "23604a", "3a8a6b")
    gold_dark, gold_mid, gold_light = ramp("9a6410", "efb81f", "fff0a0")
    glow, glow_light = ramp("ffcf6b", "fff0b8")

    # Brick walls.
    rect(t, 3, 14, w - 4, 60, INK)
    for y in range(15, 60):
        for x in range(4, w - 4):
            row = y // 3
            joint = y % 3 == 0 or (x + row % 2 * 3) % 6 == 0
            t[y][x] = brick_dark if joint else brick_light if (x // 6 * 7 + row * 5) % 11 == 0 else brick
    # Stone columns at the corners, and on both sides of the door.
    for x in (4, 33, 59, w - 8):
        for y in range(28, 60):
            rect(t, x, y, x + 3, y, stone_low if y % 5 == 0 else stone)
            t[y][x], t[y][x + 3] = stone_light, stone_dark

    # A pediment with a coin in it, on top of the cornice.
    for y in range(1, 11):
        half = 4 + (y - 1) * 3.4
        rect(t, round(48 - half) - 1, y, round(47 + half) + 1, y, INK)
        if y > 1:
            rect(t, round(48 - half) + 1, y, round(47 + half) - 1, y, stone)
            rect(t, round(48 - half) + 1, y, round(48 - half) + 3, y, stone_light)
    for y in range(2, 11):
        for x in range(43, 53):
            r = math.hypot(x + 0.5 - 48, y + 0.5 - 6.5)
            if r < 4.1:
                t[y][x] = gold_dark if r > 3.1 else gold_mid
    rect(t, 47, 4, 48, 8, gold_light)
    rect(t, 1, 10, w - 2, 14, INK)
    rect(t, 2, 11, w - 3, 11, stone_light)
    rect(t, 2, 12, w - 3, 12, stone)
    rect(t, 2, 13, w - 3, 13, stone_dark)

    # The sign.
    rect(t, 25, 15, 70, 26, INK)
    rect(t, 26, 16, 69, 25, gold_mid)
    rect(t, 27, 17, 68, 24, green)
    rect(t, 27, 17, 68, 17, green_dark)
    letters(t, 31, 18, "BANK", 9, gold_mid, gold_light)
    letters(t, 32, 18, "BANK", 9, gold_mid, gold_light)

    # Barred windows, lit from inside.
    for x0 in (10, 66):
        rect(t, x0, 35, x0 + 20, 52, INK)
        rect(t, x0 + 1, 36, x0 + 19, 51, stone)
        rect(t, x0 + 1, 36, x0 + 19, 36, stone_light)
        rect(t, x0 + 3, 38, x0 + 17, 49, glow)
        rect(t, x0 + 3, 38, x0 + 17, 41, glow_light)
        for x in range(x0 + 3, x0 + 19, 4):
            rect(t, x, 38, x, 49, IRON[0])
        rect(t, x0 + 3, 44, x0 + 17, 44, IRON[0])
        rect(t, x0 - 1, 51, x0 + 21, 53, INK)
        rect(t, x0, 52, x0 + 20, 52, stone_light)

    # Double doors.
    rect(t, 40, 35, 55, 60, INK)
    for x in (41, 48):
        rect(t, x, 36, x + 6, 59, green)
        rect(t, x, 36, x, 59, green_light)
        rect(t, x + 2, 38, x + 5, 45, glow)
        rect(t, x + 2, 38, x + 5, 39, glow_light)
        rect(t, x + 2, 49, x + 5, 57, green_dark)
    rect(t, 47, 36, 47, 59, INK)
    rect(t, 45, 47, 46, 48, gold_light)
    rect(t, 48, 47, 49, 48, gold_light)

    for x0, x1 in ((8, 32), (37, 58), (64, 88)):
        awning(t, x0, 28, x1, stone_light, stone_low, green_light, green)

    # Steps.
    rect(t, 1, 59, w - 2, 63, INK)
    rect(t, 2, 60, w - 3, 60, stone_light)
    rect(t, 2, 61, w - 3, 63, stone_low)
    rect(t, 37, 61, 58, 61, stone_light)
    rect(t, 37, 62, 58, 63, stone)
    return t


def awning(t, x0, y0, x1, white, white_low, stripe, stripe_low):
    for y in range(y0, y0 + 7):
        rect(t, x0, y, x1, y, INK)
        for x in range(x0 + 1, x1):
            pale = (x - x0 - 1) // 4 % 2
            if y > y0:
                t[y][x] = (white if pale else stripe) if y < y0 + 4 else (white_low if pale else stripe_low)
    for x in range(x0 + 1, x1):
        if (x - x0 - 1) % 4 in (0, 3):
            t[y0 + 6][x] = INK


def barrel(t, x, y, top=None):
    """9 wide and 12 high, with the top left corner at (x, y). It can be open, and full of something."""
    dark, low, mid, light = TIMBER
    rect(t, x, y + 1, x + 8, y + 10, INK)
    rect(t, x + 1, y, x + 7, y + 11, INK)
    for i, color in enumerate((mid, light, mid, mid, low, low, dark)):
        rect(t, x + 1 + i, y + 1, x + 1 + i, y + 10, color)
    for dy in (3, 8):
        rect(t, x, y + dy, x + 8, y + dy, IRON[2])
        rect(t, x + 6, y + dy, x + 8, y + dy, IRON[1])
    if top:
        for i in range(7):
            rect(t, x + 1 + i, y - (1 if i % 3 else 0), x + 1 + i, y + 1, top[i % len(top)])


def store():
    """The general store: 2x2 tiles, with a wooden false front and goods piled up outside."""
    w = N * 2
    t = canvas(w, N * 2)
    dark, low, mid, light = TIMBER
    cream, cream_low = ramp("f3e3bd", "d2b98a")
    blue_dark, blue, blue_light = ramp("1e3a56", "2f5a80", "5585ac")
    red, red_low = ramp("cf4a35", "96291d")
    glow, glow_light = ramp("ffcf6b", "fff0b8")

    # The front: boards, taller than the building behind it.
    rect(t, 3, 5, w - 4, 60, INK)
    for y in range(6, 60):
        for x in range(4, w - 4):
            t[y][x] = blue_dark if y % 4 == 1 else blue_light if y % 4 == 2 and x < 40 else blue
    rect(t, 14, 1, 49, 6, INK)
    rect(t, 15, 2, 48, 5, blue)
    rect(t, 15, 2, 48, 2, blue_light)
    rect(t, 1, 5, 13, 8, INK)
    rect(t, 50, 5, w - 2, 8, INK)
    rect(t, 2, 6, 13, 6, cream)
    rect(t, 2, 7, 13, 7, cream_low)
    rect(t, 50, 6, w - 3, 6, cream)
    rect(t, 50, 7, w - 3, 7, cream_low)
    for x in (4, w - 7):
        rect(t, x, 9, x + 2, 59, cream)
        rect(t, x + 2, 9, x + 2, 59, cream_low)

    # The sign.
    rect(t, 9, 10, 54, 22, INK)
    rect(t, 10, 11, 53, 21, cream_low)
    rect(t, 11, 12, 52, 20, cream)
    for dx in (0, 1):
        letters(t, 13 + dx, 13, "STORE", 8, red_low, red)

    # A window full of goods, and a door.
    rect(t, 9, 32, 33, 50, INK)
    rect(t, 10, 33, 32, 49, cream)
    rect(t, 11, 34, 31, 48, glow)
    rect(t, 11, 34, 31, 36, glow_light)
    rect(t, 11, 41, 31, 41, low)
    rect(t, 11, 48, 31, 48, low)
    jars = ramp("cf4a35", "3a8a6b", "e8e2d0", "8a4b20", "5585ac")
    for i in range(5):
        rect(t, 12 + i * 4, 38, 14 + i * 4, 40, jars[i])
        rect(t, 12 + i * 4, 37, 14 + i * 4, 37, dark)
    for i, h in enumerate((4, 5, 3, 5)):
        rect(t, 12 + i * 5, 48 - h, 15 + i * 5, 47, jars[(i * 2 + 2) % 5])
        rect(t, 12 + i * 5, 48 - h, 15 + i * 5, 48 - h, cream)
    rect(t, 21, 33, 21, 49, cream)
    rect(t, 38, 33, 52, 60, INK)
    rect(t, 39, 34, 51, 59, low)
    rect(t, 39, 34, 39, 59, light)
    rect(t, 41, 36, 49, 45, INK)
    rect(t, 42, 37, 48, 44, glow)
    rect(t, 42, 37, 48, 38, glow_light)
    rect(t, 45, 37, 45, 44, INK)
    rect(t, 41, 49, 49, 57, mid)
    rect(t, 41, 49, 49, 49, dark)
    rect(t, 49, 47, 50, 48, ramp("fff0a0")[0])

    awning(t, 6, 24, 57, cream, cream_low, red, red_low)

    # The porch, with a barrel of apples, a sack of flour and a barrel.
    rect(t, 1, 59, w - 2, 63, INK)
    rect(t, 2, 60, w - 3, 60, light)
    rect(t, 2, 61, w - 3, 63, mid)
    for x in range(8, w - 3, 8):
        rect(t, x, 61, x, 63, dark)
    barrel(t, 5, 48, ramp("cf4a35", "e2714f", "96291d"))
    for y in range(50, 60):
        half = 5 if y > 52 else 3 if y != 51 else 2
        rect(t, 20 - half, y, 20 + half, y, INK)
        rect(t, 21 - half, y, 19 + half, y, cream if y < 57 else cream_low)
    rect(t, 18, 55, 22, 55, red)
    barrel(t, 53, 48)
    return t


GROUND_TILES = 4


def fieldstone(t, cx, cy, rx, ry, rng):
    """A rounded stone, half buried. Wraps around at the sides."""
    dark, low, mid, light = ramp("4a3a2c", "7b6b59", "9c8b75", "bdac93")
    lump = rng.uniform(0, 6)
    for y in range(int(cy - ry) - 2, int(cy + ry) + 3):
        for x in range(int(cx - rx) - 2, int(cx + rx) + 3):
            dx, dy = (x + 0.5 - cx) / rx, (y + 0.5 - cy) / ry
            r = math.hypot(dx, dy) / (1 + 0.07 * math.sin(3 * math.atan2(dy, dx) + lump))
            if r < 1:
                lit = -dx * 0.5 - dy * 0.9
                color = dark if r > 0.78 and lit < 0.35 else light if lit > 0.45 else mid if lit > -0.25 else low
                t[y][x % len(t[0])] = color


def ground(grass, dirt):
    """The two layers that are too tough to dig, as one picture, several tiles wide so that it doesn't
    look repetitive: grass, and then dark earth full of stones, down to where the dirt starts."""
    rng = random.Random(21)
    w = N * GROUND_TILES
    average = sum(sum(px[:3]) for row in dirt for px in row) / N / N
    t = canvas(w, N * 2)
    waves = [(k, rng.uniform(0.5, 1.3), rng.uniform(0, 6)) for k in (3, 5, 8, 13)]
    for x in range(w):
        edge = 57 + sum(a * math.sin(math.tau * k * x / w + p) for k, a, p in waves) + rng.uniform(-0.8, 0.8)
        for y in range(N * 2):
            px = dirt[y % N][x % N]
            if y < edge:
                # The same waves as in the dirt, but softer.
                k = 1 + 0.55 * (sum(px[:3]) / average - 1) + rng.uniform(-0.03, 0.03)
                depth = y / (N * 2)
                t[y][x] = shade([a + (b - a) * depth for a, b in zip((104, 68, 44), (134, 90, 54))], k)
            else:
                t[y][x] = px
    for cx, cy, rx, ry in (
        (9, 26, 5.5, 3.6), (27, 43, 7.0, 4.4), (41, 24, 3.4, 2.4), (52, 36, 4.4, 3.0), (66, 48, 5.6, 3.4),
        (76, 27, 6.4, 4.0), (91, 41, 3.6, 2.6), (104, 30, 4.6, 3.2), (113, 47, 6.6, 4.2), (6, 47, 3.2, 2.2),
        (86, 52, 2.4, 1.7), (58, 21, 2.2, 1.6), (17, 36, 2.2, 1.6), (123, 22, 2.6, 1.9),
    ):
        fieldstone(t, cx, cy, rx, ry, rng)
    for x in range(w):
        shadow = 0
        for y in range(N):
            r, g, b, _ = px = grass[y][x % N]
            if g > r:
                t[y][x] = px
                shadow = 2
            elif shadow:
                t[y][x] = shade(t[y][x], 0.7)
                shadow -= 1
    return t


def platinum(dirt):
    """Crystals, to tell it apart from the lumps of silver."""
    tile = rock_pocket(dirt, random.Random(12))
    dark, low, mid, light, white = ramp("1d3a44", "3f7f8c", "7cc3cc", "c2f0f2", "ffffff")
    for cx, base, tip, half in ((10, 24, 11, 3), (22, 24, 10, 3), (16, 26, 6, 4)):
        for y in range(tip, base + 1):
            h = min(half, (y - tip) * 0.8)
            for x in range(round(cx - h) - 1, round(cx + h) + 2):
                d = x - cx
                if abs(d) > h:
                    tile[y][x] = dark
                else:
                    tile[y][x] = light if d < -h / 3 else mid if d < h / 3 else low
        rect(tile, cx - half, base + 1, cx + half, base + 1, dark)
    glint(tile, 14, 13, 2)
    glint(tile, 21, 15)
    return tile


# --- The miner, facing right. ---

SKIN, SKIN_DARK = ramp("f0b98a", "c98a5c")
SHIRT, SHIRT_DARK = ramp("d2452f", "96291d")
DENIM, DENIM_DARK = ramp("3f6fb5", "294a80")
BOOT, BEARD, EYE = ramp("4a2c18", "8a4b20", "20140c")
HAT, HAT_LIGHT, HAT_DARK = ramp("f2c12e", "ffe780", "b98412")
LAMP, WOOD, STEEL, STEEL_LIGHT = ramp("fffbd6", "8a5a2b", "8e9aa6", "dfe7ee")


def leg(tile, hip, knee, foot, color):
    line(tile, hip, knee, color, 3.4)
    line(tile, knee, foot, color, 3.0)
    line(tile, foot, (foot[0] + 1.6, foot[1]), BOOT, 2.8)


def arm(tile, shoulder, elbow, hand, color):
    line(tile, shoulder, elbow, color, 2.8)
    line(tile, elbow, hand, color, 2.4)
    line(tile, hand, hand, SKIN, 2.6)


def pickaxe(tile, hand, angle):
    """Angle of the handle in degrees: 0 points right, 90 points up."""
    c, s = math.cos(math.radians(angle)), -math.sin(math.radians(angle))
    head = (hand[0] + 9 * c, hand[1] + 9 * s)
    line(tile, (hand[0] - 3 * c, hand[1] - 3 * s), head, WOOD, 1.7)
    for side in (1, -1):
        mid = (head[0] - 3 * side * s, head[1] + 3 * side * c)
        tip = (head[0] - 5.6 * side * s - 2 * c, head[1] + 5.6 * side * c - 2 * s)
        line(tile, head, mid, STEEL, 2.3)
        line(tile, mid, tip, STEEL_LIGHT, 1.5)


def head(tile, x, y, blink=False):
    """The top left corner of the face is at (x, y)."""
    rect(tile, x, y, x + 6, y + 5, SKIN)
    rect(tile, x, y, x, y + 4, SKIN_DARK)
    rect(tile, x + 7, y + 2, x + 7, y + 3, SKIN)  # Nose.
    rect(tile, x + 1, y + 4, x + 6, y + 6, BEARD)
    rect(tile, x + 2, y + 7, x + 5, y + 7, BEARD)
    rect(tile, x + 4, y + (2 if blink else 1), x + 4, y + 2, EYE)
    helmet(tile, x, y)
    rect(tile, x + 6, y - 4, x + 7, y - 3, LAMP)


def helmet(tile, x, y):
    rect(tile, x, y - 5, x + 5, y - 5, HAT_LIGHT)
    rect(tile, x - 1, y - 4, x + 6, y - 2, HAT)
    rect(tile, x - 1, y - 4, x - 1, y - 2, HAT_DARK)
    rect(tile, x - 1, y - 1, x + 8, y - 1, HAT_DARK)


def body(tile, x, y):
    rect(tile, x, y, x + 7, y + 8, SHIRT)
    rect(tile, x, y, x + 1, y + 8, SHIRT_DARK)
    rect(tile, x + 1, y + 4, x + 7, y + 9, DENIM)
    rect(tile, x, y + 5, x + 1, y + 9, DENIM_DARK)
    rect(tile, x + 5, y, x + 5, y + 4, DENIM)  # Strap.


def finish(tile):
    inside = {(x, y) for y in range(N) for x in range(N) if tile[y][x][3]}
    outline(tile, inside, INK)
    return tile


def side_view(feet, bob=0, back=None, front=None, pick=None, blink=False, lean=0):
    """Feet are (knee, foot) for the back and front leg; arms are (elbow, hand)."""
    tile = [[CLEAR] * N for _ in range(N)]
    x, y = 11, 13 + bob
    if back:
        arm(tile, (x + 5 + lean, y + 2), *back, SHIRT_DARK)
    leg(tile, (x + 3, y + 9), *feet[0], DENIM_DARK)
    leg(tile, (x + 4.5, y + 9), *feet[1], DENIM)
    body(tile, x, y)
    head(tile, x + 1 + lean, y - 7, blink)
    if pick:
        pickaxe(tile, *pick)
    if front:
        arm(tile, (x + 3.5 + lean, y + 2.5), *front, SHIRT)
    return finish(tile)


def idle(frame):
    feet = (((13.5, 25), (13, 29.5)), ((17, 25), (17, 29.5)))
    b = frame
    return side_view(feet, b, front=((12.5, 18 + b), (14, 21.5 + b)), back=((19, 18 + b), (20, 21 + b)), blink=frame == 1)


def walk(frame):
    def step(phase):
        s, lift = math.sin(phase), max(0, math.cos(phase))
        foot = (15 + 5 * s, 29.5 - 3 * lift)
        return (15.8 + 2.8 * s + 1.2 * lift, 25 - lift), foot

    phase = frame / 6 * math.tau
    swing = 4 * math.sin(phase)
    bob = 0 if frame % 3 == 0 else 1
    return side_view(
        (step(phase + math.pi), step(phase)),
        bob,
        front=((13.5 - swing * 0.6, 18 + bob), (15 - swing, 21 + bob)),
        back=((16.5 + swing * 0.6, 18 + bob), (17.5 + swing, 21 + bob)),
    )


def climb(frame):
    """Seen from behind, one hand and the opposite foot up."""
    tile = [[CLEAR] * N for _ in range(N)]
    up = 1 if frame else -1
    for side in (-1, 1):
        high = side == up
        line(tile, (16 + 2 * side, 21), (16 + 4 * side, 25 - (0 if high else 3)), DENIM, 3.4)
        line(tile, (16 + 4 * side, 25 - (0 if high else 3)), (16 + 3 * side, 29 - (0 if high else 4)), DENIM_DARK, 3.0)
        line(tile, (16 + 3 * side, 29.5 - (0 if high else 4)), (16 + 4 * side, 29.5 - (0 if high else 4)), BOOT, 2.8)
        arm(tile, (16 + 3.5 * side, 14), (16 + 7 * side, 12 - (2 if high else -2)), (16 + 8 * side, 7 if high else 12), SHIRT)
    rect(tile, 12, 12, 19, 20, SHIRT)
    rect(tile, 12, 16, 19, 21, DENIM)
    rect(tile, 13, 12, 13, 16, DENIM)
    rect(tile, 18, 12, 18, 16, DENIM)
    rect(tile, 13, 6, 18, 11, BEARD)
    rect(tile, 13, 1, 18, 1, HAT_LIGHT)
    rect(tile, 12, 2, 19, 5, HAT)
    rect(tile, 11, 6, 20, 6, HAT_DARK)
    return finish(tile)


def fall(frame):
    wave = 2 if frame else 0
    feet = (((11, 24), (8 + wave, 28)), ((18, 24), (20 - wave, 28)))
    return side_view(feet, front=((10, 11), (7, 7 + wave)), back=((21, 11), (24, 8 - wave)))


def dig(frame):
    feet = (((12.5, 25), (10.5, 29.5)), ((18.5, 25), (19, 29.5)))
    hand, angle, lean = [
        ((12, 10), 125, -1),
        ((19, 12), 70, 0),
        ((21, 18), 5, 1),
        ((20.5, 19), -20, 1),
    ][frame]
    elbow = ((12 + hand[0]) / 2, (15 + hand[1]) / 2 + 1.5)
    return side_view(feet, front=(elbow, hand), back=(((18 + hand[0]) / 2, (14 + hand[1]) / 2), hand), pick=(hand, angle), lean=lean)


def main():
    path = ASSETS / "64x64_tileset.png"
    tiles = read_png(path)
    dirt = get_tile(tiles, DIRT, 10)
    for slot, tile in ((CRACKS, cracks()), (SILVER, silver(dirt)), (GOLD, gold(dirt)), (GEM, gem(dirt))):
        put_tile(tiles, slot, tile, 10)
    dug = tunnel(dirt)
    put_tile(tiles, TUNNEL, dug, 10)
    put_tile(tiles, LADDER, ladder(dug), 10)
    put_tile(tiles, SOFT_ROCK, soft_rock(get_tile(tiles, ROCK, 10)), 10)
    put_tile(tiles, BORDER, bedrock(), 10)
    put_tile(tiles, SKY, canvas(N, N), 10)  # See-through: sky.png is behind it.
    water = get_tile(tiles, WATER, 10)
    for i, slot in enumerate(WATER_FRAMES):
        put_tile(tiles, slot, ripple(water, i / len(WATER_FRAMES)), 10)
    picture = tower()
    for j, row in enumerate(TOWER):
        for i, slot in enumerate(row):
            put_tile(tiles, slot, [r[i * N : (i + 1) * N] for r in picture[j * N : (j + 1) * N]], 10)
    put_tile(tiles, PLATINUM, platinum(dirt), 10)
    picture = ground(get_tile(tiles, GRASS, 10), dirt)
    for j, slot in enumerate(GROUND):
        for i in range(GROUND_TILES):
            put_tile(tiles, slot + i, [r[i * N : (i + 1) * N] for r in picture[j * N : (j + 1) * N]], 10)
    for slot in UNUSED:
        put_tile(tiles, slot, canvas(N, N), 10)
    write_png(path, tiles)

    # The back of the car, and then the front.
    car = [back + front for back, front in zip(car_back(), car_front())]
    write_png(ASSETS / "elevator.png", double(car))

    write_png(ASSETS / "bank.png", double(bank()))
    write_png(ASSETS / "store.png", double(store()))
    write_png(ASSETS / "sky.png", double(sky()))
    write_png(ASSETS / "clouds.png", double([sum(rows, []) for rows in zip(*map(cloud, CLOUDS))]))

    # The order matters: see the frame numbers in src/systems/miner.rs.
    frames = [idle(i) for i in range(2)] + [walk(i) for i in range(6)]
    frames += [climb(i) for i in range(2)] + [fall(i) for i in range(2)] + [dig(i) for i in range(4)]
    sheet = [[CLEAR] * (8 * N * 2) for _ in range(2 * N * 2)]
    for slot, tile in enumerate(frames):
        put_tile(sheet, slot, tile, 8)
    write_png(ASSETS / "miner.png", sheet)


if __name__ == "__main__":
    main()
