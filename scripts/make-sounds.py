#!/usr/bin/env python3
"""Makes the sounds that we have no recordings of: assets/hammer.wav and assets/clunk.wav.

Usage: ./scripts/make-sounds.py    (Standard library only. Same output every time.)
"""

import array
import math
import random
import sys
import wave
from pathlib import Path

ASSETS = Path(__file__).resolve().parent.parent / "assets"
RATE = 22050


def hit(out, start, tones, click, gain=1.0):
    """Something being struck: tones of (frequency, loudness, seconds to fade), and a burst of noise."""
    rng = random.Random(round(start * 1000) + len(tones))
    first, noise = round(start * RATE), 0.0
    for i in range(first, len(out)):
        t = (i - first) / RATE
        v = sum(a * math.exp(-t / fade) * math.sin(math.tau * f * t) for f, a, fade in tones)
        # Smoothed a little, so that it knocks instead of hissing.
        noise += 0.45 * (rng.uniform(-1, 1) - noise)
        out[i] += gain * (v + click * noise * math.exp(-t / 0.006))


def write(name, samples):
    peak = max(map(abs, samples))
    fade = RATE // 100
    for i in range(fade):
        samples[-1 - i] *= i / fade
    data = array.array("h", (round(v / peak * 0.9 * 32767) for v in samples))
    if sys.byteorder == "big":
        data.byteswap()
    with wave.open(str(ASSETS / name), "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(RATE)
        f.writeframes(data.tobytes())


def main():
    # Three knocks on wood. The pitch goes up as the nail goes in.
    hammer = [0.0] * round(0.52 * RATE)
    for start, pitch, gain in ((0.0, 1.0, 0.85), (0.15, 1.06, 0.9), (0.30, 1.14, 1.0)):
        wood = [(310 * pitch, 1.0, 0.030), (655 * pitch, 0.6, 0.018), (1480 * pitch, 0.35, 0.009)]
        nail = [(3150 * pitch, 0.16, 0.022)]
        hit(hammer, start, wood + nail, 1.3, gain)
    write("hammer.wav", hammer)

    # One dull thud, with a bit of pickaxe in it.
    clunk = [0.0] * round(0.28 * RATE)
    hit(clunk, 0.0, [(118, 1.0, 0.055), (187, 0.7, 0.040), (421, 0.3, 0.020), (1130, 0.12, 0.030)], 0.8)
    write("clunk.wav", clunk)


if __name__ == "__main__":
    main()
