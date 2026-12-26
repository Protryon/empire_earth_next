"""Test the effect of an escort arriving before the guns on matched approaches."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import contact_orders as orders

s = orders.scout.s


def close():
    armies = [(s.CATAPHRACT,)*11, (s.LANCER,)*11, (s.PIKE,)*6+(s.CATAPHRACT,)*5,
              (s.CATAPHRACT,)*3+(s.PILUM,)*8]
    guards = [(s.BOW,)*2, (s.COMPOSITE,)*8, (s.PIKE,)*10, (s.CATAPHRACT,)*7,
              (s.PIKE,)*3+(s.COMPOSITE,)*4+(s.CATAPHRACT,)*2]
    for a, army in enumerate(armies):
        for d, guard in enumerate(guards):
            for seat in (1, 2):
                for cover, site in enumerate(forts()):
                    yield dict(team=a, enemy=d, cover=cover), s.Battle(
                        f"ride{a}_{d}_{cover}", 2459, army+(s.GUN,)*2, site+(s.BARRACKS,)+guard,
                        seat=seat, response="hunt", gap=20, width=12, start_epoch=4)


def forts(i=0):
    tower, wall = s.TOWERS[i], s.WALLS[i]
    return [(), (tower,), (tower, tower)+(wall,)*9]


def trailing():
    armies = [(s.CATAPHRACT,)*11, (s.LANCER,)*8+(s.PIKE,)*3]
    guards = [(s.BOW,)*2, (s.PIKE,)*3, (s.CATAPHRACT,)*7]
    for a, army in enumerate(armies):
        for d, guard in enumerate(guards):
            for seat in (1, 2):
                for lag in (12, 22):
                    for cover, site in enumerate(forts()):
                        yield dict(team=a, enemy=d, cover=cover, lag=lag), s.Battle(
                            f"head{a}_{d}_{lag}_{cover}", 2459, army+(s.GUN,)*2, site+(s.BARRACKS,)+guard,
                            seat=seat, response="hunt", gap=12, width=12, start_epoch=4, battery_lag=lag)


def paired():
    """Keep the same site, lines and reserves for all three starting distances."""
    for era, (horse, foot, archer, weapon) in enumerate(((s.LANCER, s.PIKE, s.JAVELIN, s.GUN),
                                                       (s.KNIGHT, s.PIKEMAN, s.LONGBOW, s.TREBUCHET))):
        attack = (horse,)*10+(foot,)*4+(weapon,)*4
        guards = [(archer,)*3, (foot,)*4, (horse,)*6, (horse,)*5+(foot,)*4+(archer,)*3]
        for d, guard in enumerate(guards):
            for seat in (1, 2):
                for cover, site in enumerate(forts(era)):
                    cases = [s.Battle(f"ahead{era}_{d}_{cover}_{lag}", 4027, attack, site+(s.BARRACKS,)+guard,
                                      seat=seat, response="hunt", gap=16, width=10, start_epoch=3+2*era,
                                      battery_lag=lag) for lag in (0, 10, 24)]
                    footprint = tuple(sorted({(x, y) for b in cases for _, _, x, y in b.slots()}))
                    for b in cases:
                        yield dict(team=era, enemy=d, cover=cover, lag=b.battery_lag), replace(b, footprint=footprint)


def light():
    """Remove two guns at the same paired sites against both mounted defenses."""
    for meta, battle in paired():
        if meta["enemy"] >= 2:
            yield meta, replace(battle, attack=battle.attack[:-2])


PANELS = dict(close=close, trailing=trailing, paired=paired, light=light)


def check_sites(rows):
    sites = {}
    for row in rows:
        key = tuple(row[k] for k in ("team", "enemy", "side", "cover"))
        if sites.setdefault(key, row["site"]) != row["site"]:
            raise ValueError("different site for a different starting distance")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("panel", choices=PANELS)
    p.add_argument("output", type=Path)
    options = p.add_mutually_exclusive_group()
    options.add_argument("--trial", action="store_true")
    options.add_argument("--report", nargs=3, type=Path, metavar=("CONTROL", "TRIAL", "GROUPS"))
    args = p.parse_args()
    panel = list(PANELS[args.panel]())
    if args.report:
        rows = orders.report(panel, *args.report)
        if args.panel in ("paired", "light"):
            check_sites(rows)
        orders.scout.score.csv_file(args.output, rows)
    else:
        games = orders.schedule(panel, args.trial)
        args.output.write_text(json.dumps([b.record() for b in games], indent=2)+"\n")


if __name__ == "__main__":
    main()
