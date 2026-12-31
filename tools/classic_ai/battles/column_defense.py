"""Hold the defender's list-price budget constant against Yellow's first column."""

import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gun_charge
from escort_screen import MARCHES
import scenarios as s
import score

# Each rider replaces two Phalanxes. Keep the infantry upgrade orders
# and the stable choices available to a Dark Age player.
RIDERS = (s.HORSE, s.LANCER, s.CATAPHRACT)
ARMORED = (s.CATAPHRACT, s.KNIGHT)
SECONDS = 480


def group(base, columns=False):
    forts = tuple(u for u in base.defense if u in s.BUILDINGS)
    arms = [replace(base, response="hunt", footprint=())]
    for kind in (ARMORED if columns else RIDERS):
        for n in ((4, 8, 16) if columns else (8, 16)):
            defense = forts + (s.PIKE,)*(44-2*n) + (kind,)*n
            arms.append(replace(arms[0], label=f"{base.label}_{kind}_{n}", defense=defense))
    tiles = tuple(sorted({(x, y) for b in arms for _, _, x, y in b.slots()}))
    for b in arms:
        field = [u for u in b.defense if u not in s.BUILDINGS]
        if score.cost(field) != 2640:
            raise ValueError("different troop prices")
        yield replace(b, footprint=tiles)


def schedule(columns=False):
    if columns:
        # Repeat the Yellow roster elsewhere, then change the makeup of
        # the same 28-man escort. Include three other observed columns.
        arms = {"yellow": gun_charge.LINE,
                "regular": tuple(s.COMPOSITE if u == gun_charge.CROSS else u for u in gun_charge.LINE),
                "spears": tuple(s.PIKE if u == gun_charge.CROSS else u for u in gun_charge.LINE)}
        arms.update({f"column{k}": v for k, v in MARCHES.items()})
        for name, arm in arms.items():
            for seat, site, gap, width in ((1, 1843, 16, 10), (2, 1982, 20, 11)):
                for tower in (0, 2):
                    guards = (s.TOWER,)*tower + (s.BARRACKS,) + (s.PIKE,)*44
                    battle = s.Battle(f"{name}_{tower}", site, arm, guards, seat=seat, gap=gap,
                                      width=width, facing=3-2*seat, response="hunt", start_epoch=5,
                                      guard_upgrades="line")
                    yield from group(battle, columns=True)
        return
    regular = gun_charge.schedule(equipment="line")[::2]
    close = gun_charge.schedule(equipment="line", screen=True)
    for b in regular + close:
        if b.defense.count(s.PIKE) == 44:
            yield from group(b)


def compare(root, columns=False):
    games = list(schedule(columns))
    cases = [s.Battle.read(row) for row in json.loads((root / "cases.json").read_text())]
    if games != cases or json.loads((root / "setup.json").read_text())["seconds"] != SECONDS:
        raise ValueError("unexpected mounted reserve experiment")
    rows = score.score(root, quiet=True)
    width = 1 + (3*len(ARMORED) if columns else 2*len(RIDERS))
    for i, (case, row) in enumerate(zip(games, rows, strict=True)):
        if row["site"] != rows[i-i%width]["site"] or row["improved_cost"] != 840:
            raise ValueError("different site or Phalanx upgrade budget")
        row["formation"] = case.label.partition("_")[0]
        row["mounted_type"] = next((kind for kind in (ARMORED if columns else RIDERS)
                                   if kind in case.defense), "")
        row["mounted_count"] = case.defense.count(row["mounted_type"])
        row["phalanxes"] = case.defense.count(s.PIKE)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--score", type=Path)
    parser.add_argument("--columns", action="store_true")
    args = parser.parse_args()
    if args.score:
        score.csv_file(args.out, compare(args.score, args.columns))
    else:
        args.out.write_text(json.dumps([b.record() for b in schedule(args.columns)]))


if __name__ == "__main__":
    main()
