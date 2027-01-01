#!/usr/bin/env python3
"""Puts Freeciv's unit pictures together for the browser table, until there are our own.

    python3 scripts/table-units.py FREECIV   # a checkout of github.com/freeciv/freeciv

Writes services/table/art/freeciv/units.webp, a cell for each unit in the order of the game and
named in units.txt beside it, twice as large as in Freeciv. The pictures are under the GNU GPL,
version 2 or later, see the README there. Needs Pillow.
"""
import re
import sys
from pathlib import Path

from PIL import Image

WIDTH, HEIGHT, ACROSS = 64, 48, 10
# Our unit, and the one in Freeciv's set "amplio2" that comes closest.
UNITS = """
Settler settlers | Worker worker | Scout early_explorer | Explorer explorer | Marine marines
Modern Paratrooper paratroopers | Warrior warriors | Archer archers | Spearman phalanx
Swordsman legion | Chariot chariot | Horseman horsemen | Pikeman pikemen | Longbowman arbalests
Musketman musketeers | Knight knights | Rifleman line_infantry | Cavalry dragoons
Infantry riflemen | Tank tank | Mech Infantry mech_inf | Modern Armor armor | Catapult catapult
Cannon cannon_alternative | Artillery artillery | Radar Artillery longrange_howitzer
Cruise Missile cruise_missile | Tactical Nuke nuclear | ICBM nuclear | Galley trireme
Caravel cog | Frigate frigate | Galleon galleon | Ironclad ironclad | Transport transport
Carrier carrier | Submarine submarine | Destroyer destroyer | Battleship battleship
AEGIS Cruiser aegis_cruiser | Nuclear Submarine submarine | Fighter fighter | Bomber bomber
Helicopter helicopter | Jet Fighter jetfighter | Stealth Fighter stealth_fighter
Stealth Bomber stealth_bomber | Leader barbarian_leader_alternative | Army leader
Jaguar Warrior militia | Bowman archers | Hoplite gladiators | Impi warriors | Legionary legion
Immortals phalanx | War Chariot chariot | Rider mounted_archers | Mounted Warrior horsemen
Musketeer musketeers | Samurai samurai | War Elephant elephants | Cossack uhlan
Panzer heavy_tank | Man-O-War frigate_alternative | F-15 strikejet | Privateer flagship
Keshik mounted_archers | Conquistador dragoons | Berserk barbarian_leader | Sipahi uhlan
Gallic Swordsman barbarian_leader | Ansar Warrior dromedari | Numidian Mercenary phalanx
Hwach'a ballista | Medieval Infantry halberdiers | Guerilla partisan | Enkidu Warrior warriors
Three-Man Chariot chariot | Carrack galleon_alternative | Swiss Mercenary pikemen
Trebuchet trebuchet | Chasqui Scout early_explorer | Javelin Thrower warriors
Dromon quinquireme | Cruiser cruiser | Crusader crusaders | Ancient Cavalry horsemen
Curragh rowboat | Paratrooper paratroopers | TOW Infantry stormtroopers | Flak howitzer
Mobile SAM armored_recon_vehicle
"""


def pictures(folder):
    """Each picture by its name, cut out of the sheets as their .spec files say."""
    found = {}
    for name in ["units", "extra_units", "worker_unit"]:
        sheet = Image.open(folder / f"{name}.png").convert("RGBA")
        for line in (folder / f"{name}.spec").read_text(encoding="utf-8").splitlines():
            cell = re.match(r'\s*(\d+),\s*(\d+),\s*"u\.(\w+)_Idle:0"', line)
            if cell:
                left, top = 1 + int(cell[2]) * (WIDTH + 1), 1 + int(cell[1]) * (HEIGHT + 1)
                found[cell[3]] = sheet.crop((left, top, left + WIDTH, top + HEIGHT))
    return found


def main():
    found = pictures(Path(sys.argv[1]) / "data/amplio2")
    units = [u.strip().rsplit(" ", 1) for u in re.split(r"[|\n]", UNITS) if u.strip()]
    to = Path(__file__).resolve().parent.parent / "services/table/art/freeciv"
    to.mkdir(exist_ok=True)
    rows = -(-len(units) // ACROSS)
    sheet = Image.new("RGBA", (ACROSS * WIDTH * 2, rows * HEIGHT * 2))
    for i, (_, picture) in enumerate(units):
        # In premultiplied colours, so that nothing of what is transparent shines in at the edge.
        large = found[picture].convert("RGBa").resize((WIDTH * 2, HEIGHT * 2), Image.Resampling.BICUBIC)
        sheet.paste(large.convert("RGBA"), (i % ACROSS * WIDTH * 2, i // ACROSS * HEIGHT * 2))
    sheet.save(to / "units.webp", quality=90, method=6)
    (to / "units.txt").write_text("".join(f"{unit}\t{picture}\n" for unit, picture in units))


main()
