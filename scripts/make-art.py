#!/usr/bin/env python3
"""Draws the miner (assets/miner.png), and the treasure and cracks in the tileset.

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
DIRT, CRACKS, SILVER, GOLD, GEM = 1, 12, 17, 18, 19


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
    for y in range(N):
        for x in range(N):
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
            if q not in inside and 0 <= q[0] < N and 0 <= q[1] < N:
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


# --- The miner, facing right. ---

SKIN, SKIN_DARK = ramp("f0b98a", "c98a5c")
SHIRT, SHIRT_DARK = ramp("d2452f", "96291d")
DENIM, DENIM_DARK = ramp("3f6fb5", "294a80")
BOOT, BEARD, EYE = ramp("4a2c18", "8a4b20", "20140c")
HAT, HAT_LIGHT, HAT_DARK = ramp("f2c12e", "ffe780", "b98412")
LAMP, WOOD, STEEL, STEEL_LIGHT = ramp("fffbd6", "8a5a2b", "8e9aa6", "dfe7ee")
INK = ramp("22160f")[0]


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
    write_png(path, tiles)

    # The order matters: see the frame numbers in src/systems/miner.rs.
    frames = [idle(i) for i in range(2)] + [walk(i) for i in range(6)]
    frames += [climb(i) for i in range(2)] + [fall(i) for i in range(2)] + [dig(i) for i in range(4)]
    sheet = [[CLEAR] * (8 * N * 2) for _ in range(2 * N * 2)]
    for slot, tile in enumerate(frames):
        put_tile(sheet, slot, tile, 8)
    write_png(ASSETS / "miner.png", sheet)


if __name__ == "__main__":
    main()
