"""Our cloud layers for the sky (docs/specs/terrain-textures.md "Sky"): flat-shaded clouds seen from below, tiling on all
four sides, made of periodic noise alone.

uvx --with numpy --with pillow python tools/generate_clouds.py [out dir, assets/sky by default]
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 1024
SHADED, LIT = np.array([168, 186, 214]), np.array([255, 253, 248])
SEEDS = {"near": 11, "far": 29}


def noise(seed, falloff, low, high):
    """Noise of mean 0 and deviation 1 with `low` to `high` waves a side; whole waves, so it tiles."""
    white = np.fft.fft2(np.random.default_rng(seed).standard_normal((SIZE, SIZE)))
    waves = np.fft.fftfreq(SIZE) * SIZE
    q = np.hypot(*np.meshgrid(waves, waves))
    kept = np.where((q >= low) & (q <= high), 1 / np.maximum(q, 1) ** falloff, 0)
    n = np.fft.ifft2(white * kept).real
    return (n - n.mean()) / n.std()


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def clouds(seed):
    """RGBA: three flat tones, the light from one side."""
    dx, dy = (noise(seed + k, 1.8, 1, 24) * 10 for k in (5, 6))
    y, x = np.mgrid[0:SIZE, 0:SIZE]
    n = noise(seed, 2.3, 5, 40)[(y + dy).astype(int) % SIZE, (x + dx).astype(int) % SIZE]
    lit = np.roll(n, (-14, -14), (0, 1))
    light = 0.35 + 0.35 * step(0.72, 0.78, lit) + 0.30 * step(1.25, 1.31, lit)
    alpha = 0.95 * step(0.72, 0.80, n)
    rgb = SHADED + (LIT - SHADED) * light[..., None]
    return np.dstack([rgb, alpha * 255]).clip(0, 255).astype("uint8")


if __name__ == "__main__":
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "assets/sky")
    out.mkdir(parents=True, exist_ok=True)
    for name, seed in SEEDS.items():
        Image.fromarray(clouds(seed), "RGBA").save(out / f"clouds_{name}.png", optimize=True)
