#!/usr/bin/env python3
"""Cuts the units and resources out of our own sheets, for the browser table.

    python3 scripts/table-figures.py      # needs Pillow, numpy and scipy

A sheet in services/table/art/figures has two rows of two or three figures without a
background, or on white. What takes the colour of the nation is painted magenta. A sheet
becomes units-N.webp: above the figures, with grey in place of magenta, and below only that grey.
The page lays the colour of the nation over it, and fetches a sheet when it first shows one of its
units. figures.txt says where each unit is. N counts the sheets, so a new one goes to the end.
A sheet of resources has six columns and four rows; resources.webp and resources.txt come from it.
The icons of the panels are such a sheet, too. Leaders are square portraits with a background, six
to a sheet; leaders.webp and leaders.txt come from them.
"""
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

SHEETS = {
    "units-1-start": ["Settler", "Worker", "Scout", "Warrior", "Archer", "Spearman"],
    "units-2-ancient": ["Hoplite", "Swordsman", "Legionary", "Horseman", "Chariot", "Catapult"],
    "units-3-medieval": ["Pikeman", "Medieval Infantry", "Longbowman", "Knight", "Trebuchet", "Leader"],
    "units-4-gunpowder": ["Explorer", "Musketman", "Rifleman", "Cavalry", "Cannon", "Army"],
    "units-5-industrial": ["Infantry", "Guerilla", "Marine", "Artillery", "Tank", "Flak"],
    "ships-1": ["Curragh", "Galley", "Dromon", "Caravel", "Carrack", "Galleon"],
    "air-1": ["Fighter", "Bomber", "Helicopter", "Jet Fighter", "Stealth Fighter", "Stealth Bomber"],
    "ships-2": ["Frigate", "Ironclad", "Transport", "Destroyer", "Battleship", "Submarine"],
    "units-6-modern": ["Mech Infantry", "Modern Armor", "Radar Artillery", "Mobile SAM", "TOW Infantry", "Paratrooper"],
    "unique-1": ["Bowman", "Impi", "Immortals", "Jaguar Warrior", "Javelin Thrower", "Enkidu Warrior"],
    "unique-2": ["War Chariot", "Three-Man Chariot", "Mounted Warrior", "Numidian Mercenary", "Gallic Swordsman", "Chasqui Scout"],
    "unique-3": ["Samurai", "Rider", "Keshik", "War Elephant", "Ansar Warrior", "Berserk"],
    "unique-4": ["Conquistador", "Hwach'a", "Swiss Mercenary", "Musketeer", "Cossack", "Sipahi"],
    "ships-3": ["Man-O-War", "Privateer", "Carrier", "AEGIS Cruiser", "Nuclear Submarine", "Cruiser"],
    "special-1": ["Ancient Cavalry", "Crusader", "Panzer", "Modern Paratrooper"],
    # Its last two cells are resources.
    "last-1": ["F-15", "Cruise Missile", "Tactical Nuke", "ICBM"],
}
RESOURCES = {"resources-1": (6, 4, range(24)), "last-1": (3, 2, [4, 5])}
THINGS = [
    "Horses", "Iron", "Wheat", "Cattle", "Fish", "Game",
    "Gold", "Gems", "Wine", "Incense", "Ivory", "Silk",
    "Dyes", "Furs", "Spice", "Sugar", "Tobacco", "Tropical Fruit",
    "Whales", "Oasis", "Saltpeter", "Coal", "Oil", "Rubber",
    "Aluminum", "Uranium",
]
# By the leader, as the rules name them.
LEADERS = {"leaders-1": ["Caesar", "Cleopatra", "Alexander", "Hammurabi", "Xerxes", "Hannibal"]}
# The page knows what they are, in this order.
ICONS = {"icons-1": (6, 4, range(24))}
CELL, ACROSS = 384, 8
# So many pixels of a sheet are one of a cell: a standing figure is as high in all of them.
SHRINK = 1.025
# The feet stand so far above the lower edge of a cell.
FEET = 36
# The brightest magenta is as bright as the colour of the nation itself.
BRIGHT = 0.80


def clear(sheet):
    """The sheet without its background, if that is milky white instead of transparent.

    Such a sheet still has its outline: a figure is at 245 and more, the ground at 230 and less.
    """
    if (sheet[..., 3] < 16).mean() > 0.2:
        return sheet
    rgb, alpha = sheet[..., :3].astype(float), sheet[..., 3].astype(float)
    much = np.clip((alpha - 232) / 13, 0, 1)
    # Small gaps, as between spokes, are not faint enough. They are white.
    low, span = rgb.min(-1), np.ptp(rgb, -1)
    much[(low >= 240) & (span < 8)] = 0
    # At the edge the white shines through. There a pixel takes the colour of what is inside.
    edge = ndimage.binary_dilation(much < 1, iterations=1) & (much > 0)
    solid = (much == 1) & ~edge
    near = ndimage.distance_transform_edt(~solid, return_distances=False, return_indices=True)
    rgb[edge] = rgb[near[0][edge], near[1][edge]]
    return np.concatenate([rgb, much[..., None] * 255], -1).round().astype("uint8")


def figure(sheet, column, row, columns=3, rows=2):
    """One figure, without specks around it, cut to its edges."""
    h, w = sheet.shape[0] // rows, sheet.shape[1] // columns
    cell = sheet[row * h : (row + 1) * h, column * w : (column + 1) * w].copy()
    solid = cell[..., 3] > 40
    parts, count = ndimage.label(ndimage.binary_dilation(solid, iterations=2))
    sizes = ndimage.sum(solid, parts, range(1, count + 1))
    keep = np.isin(parts, 1 + np.flatnonzero(sizes > 0.02 * sizes.max()))
    cell[~keep] = 0
    cell[cell[..., 3] < 16] = 0
    ys, xs = np.nonzero(cell[..., 3])
    return cell[ys.min() : ys.max() + 1, xs.min() : xs.max() + 1]


def split(cell):
    """The figure with its cloth in grey, and the cloth alone."""
    rgb = cell[..., :3].astype(float) / 255
    high, low = rgb.max(-1), rgb.min(-1)
    span = np.maximum(high - low, 1e-6)
    red, green, blue = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    hue = np.where(high == red, ((green - blue) / span) % 6, np.where(high == green, 2 + (blue - red) / span, 4 + (red - green) / span)) * 60
    ramp = lambda x, a, b: np.clip((x - a) / (b - a), 0, 1)
    # Magenta lies at 300 degrees; in the shade and beside skin it goes towards red.
    much = ramp(hue, 306 - 30, 306 - 12) * ramp(-hue, -357, -345) * ramp(span / np.maximum(high, 1e-6), 0.30, 0.50) * ramp(high, 0.10, 0.2)
    much = ndimage.gaussian_filter(much, 0.7)[..., None]
    grey = np.clip(high / BRIGHT, 0, 1)[..., None]
    alpha = cell[..., 3:].astype(float) / 255
    plain = np.concatenate([rgb * (1 - much) + grey * 0.8 * much, alpha], -1)
    cloth = np.concatenate([np.repeat(grey, 3, -1), alpha * much], -1)
    return plain, cloth


def small(image, size):
    """Made smaller in premultiplied colours, so that no edge gets a halo."""
    whole = Image.fromarray((np.clip(image, 0, 1) * 255).round().astype("uint8"), "RGBA")
    return whole.convert("RGBa").resize(size, Image.Resampling.LANCZOS).convert("RGBA")


def grid(to, sheets, size, name):
    """Things that take no colour, one after the other, as `name`.webp in small cells. Of each sheet
    is said how many columns and rows it has, and which of its cells are meant."""
    cells = [(sheet, columns, rows, i) for sheet, (columns, rows, wanted) in sheets.items() for i in wanted]
    whole = Image.new("RGBA", (ACROSS * size, -(-len(cells) // ACROSS) * size))
    pixels = {sheet: clear(np.array(Image.open(to / f"figures/{sheet}.webp").convert("RGBA"))) for sheet in sheets}
    for at, (sheet, columns, rows, i) in enumerate(cells):
        cut = figure(pixels[sheet], i % columns, i // columns, columns, rows).astype(float) / 255
        h, w = cut.shape[:2]
        shrink = max(h, w) / (size - 4)
        fits = (round(w / shrink), round(h / shrink))
        place = (at % ACROSS * size + (size - fits[0]) // 2, at // ACROSS * size + (size - fits[1]) // 2)
        whole.paste(small(cut, fits), place)
    whole.save(to / f"{name}.webp", quality=90, method=6)


def portraits(to):
    names = [name for sheet in LEADERS.values() for name in sheet]
    whole = Image.new("RGB", (ACROSS * 128, -(-len(names) // ACROSS) * 128))
    for n, sheet in enumerate(LEADERS):
        picture = Image.open(to / f"figures/{sheet}.webp").convert("RGB")
        side = picture.width // 3
        for i in range(6):
            x, y, at = i % 3 * side, i // 3 * side, 6 * n + i
            # Without the thin line between two of them.
            face = picture.crop((x + 6, y + 6, x + side - 6, y + side - 6)).resize((128, 128), Image.Resampling.LANCZOS)
            whole.paste(face, (at % ACROSS * 128, at // ACROSS * 128))
    whole.save(to / "leaders.webp", quality=88, method=6)
    (to / "leaders.txt").write_text("".join(f"{name}\n" for name in names))


def main():
    to = Path(__file__).resolve().parent.parent / "services/table/art"
    lines = []
    for n, (sheet, names) in enumerate(SHEETS.items()):
        pixels = clear(np.array(Image.open(to / f"figures/{sheet}.webp").convert("RGBA")))
        columns = round(pixels.shape[1] / pixels.shape[0] * 2)
        whole = Image.new("RGBA", (len(names) * CELL, 2 * CELL))
        for i, name in enumerate(names):
            cut = figure(pixels, i % columns, i // columns, columns)
            h, w = cut.shape[:2]
            shrink = max(pixels.shape[0] / 1024 * SHRINK, w / (CELL - 4), h / (CELL - FEET - 2))
            size = (round(w / shrink), round(h / shrink))
            for row, image in enumerate(split(cut)):
                whole.paste(small(image, size), (i * CELL + (CELL - size[0]) // 2, (row + 1) * CELL - FEET - size[1]))
            lines.append(f"{name}\t{n}\t{i}\n")
        whole.save(to / f"units-{n}.webp", quality=88, method=6)
    (to / "figures.txt").write_text("".join(lines))
    grid(to, RESOURCES, 128, "resources")
    (to / "resources.txt").write_text("".join(f"{name}\n" for name in THINGS))
    grid(to, ICONS, 64, "icons")
    portraits(to)


main()
