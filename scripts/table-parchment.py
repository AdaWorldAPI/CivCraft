#!/usr/bin/env python3
"""Makes the parchment behind the panels of the browser table. Needs Pillow and numpy.

Writes services/table/art/parchment.webp, which can be laid side by side without a seam.
"""
from pathlib import Path

import numpy as np
from PIL import Image

N = 384
rng = np.random.default_rng(7)
fy, fx = np.meshgrid(np.fft.fftfreq(N) * N, np.fft.fftfreq(N) * N, indexing="ij")


def clouds(power, stretch=1.0):
    """Noise made of waves that fit the picture a whole number of times, hence no seam."""
    f = np.hypot(fy, fx * stretch)
    f[0, 0] = 1
    wave = np.fft.ifft2(np.fft.fft2(rng.standard_normal((N, N))) / f**power).real
    return (wave - wave.mean()) / wave.std()


shade = 2.6 * clouds(1.9) + 1.6 * clouds(0.9) + 1.5 * clouds(0.7, 7) + 1.0 * clouds(0.1)
stains = np.clip(clouds(2.4) - 1.2, 0, 2)
color = np.array([229, 212, 173]) + shade[..., None] * np.array([1.9, 2.1, 2.4]) - stains[..., None] * np.array([9, 14, 22])
to = Path(__file__).resolve().parent.parent / "services/table/art/parchment.webp"
Image.fromarray(np.clip(color, 0, 255).astype("uint8")).save(to, quality=80, method=6)
