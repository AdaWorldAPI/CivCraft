#!/usr/bin/env python3
"""Makes the sheets of data/tilesets/civcraft small enough for a browser.

Writes services/table/art/*.webp. Run it again after a sheet has changed. Needs Pillow.
"""
from pathlib import Path

from PIL import Image

root = Path(__file__).resolve().parent.parent
to = root / "services/table/art"
to.mkdir(exist_ok=True)
for sheet in sorted((root / "data/tilesets/civcraft").glob("*.png")):
    if sheet.stem == "polar":  # the page draws no ice caps
        continue
    image = Image.open(sheet).convert("RGBA")
    image.save(to / f"{sheet.stem}.webp", quality=82, alpha_quality=100, method=6)
