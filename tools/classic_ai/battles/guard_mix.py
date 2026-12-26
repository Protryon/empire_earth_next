"""Compare defender choices at constant price on a cleared field."""
import argparse
from collections import defaultdict
from dataclasses import replace
from itertools import product
import json
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import reinforcements as relief
import scenarios as s
import score

AXES = {"line": (s.SWORD, s.PIKE), "missile": (s.BOW, s.JAVELIN), "cavalry": (s.LANCER, s.HORSE)}
UPGRADES = {"line": (s.PIKE, s.PIKEMAN), "missile": (s.BOW, s.LONGBOW),
            "cavalry": (s.LANCER, s.KNIGHT), "tower": (s.TOWER, s.TOWERS[1])}
ATTACKS = {"column": relief.COLUMN, "battery": (s.GUN,)*4+(s.PIKE,)*30}
PANELS = {"first": (2039, (12, 16), 9, 1), "second": (2069, (14, 18), 10, -1)}
RESERVES = {"reserve": (2081, (12, 16), 9, 1), "reverse": (2099, (14, 18), 10, -1)}
AGES = {"grades": PANELS["first"], "far": PANELS["second"]}
SECONDS = 195


def reserve_cases(panel):
    """Spend the standing line's 3:1 infantry/cavalry budget against town assaults."""
    return guard_cases(RESERVES[panel], (
        ("battery", ATTACKS["battery"], s.TOWER, s.PIKE, s.LANCER, s.BOW, s.JAVELIN),
        ("heavy", (s.GUN,)*6+(s.PIKE,)*25, s.TOWER, s.PIKE, s.LANCER, s.BOW, s.JAVELIN),
        ("mounted", (s.GUN,)*4+(s.LANCER,)*8+(s.ELEPHANT,)*5, s.TOWER, s.PIKE, s.LANCER, s.BOW, s.JAVELIN),
        ("column", relief.COLUMN, s.TOWERS[1], s.PIKEMAN, s.KNIGHT, s.LONGBOW, s.PILUM),
    ))


def guard_cases(field, attackers, sizes=(8, 10)):
    """Use a common footprint, including vacancies left by more expensive troops."""
    seed, gaps, width, facing = field
    for attack, force, tower, line, rider, bow, dart in attackers:
        for gap in gaps:
            groups = []
            for n in sizes:
                # Seven pikes pay for six missile troops. Four riders pay for
                # eight pikes. Keep all prices and the two towers explicit.
                for variant, troops in (
                    ("standing", (line,)*3*n+(rider,)*n),
                    ("bow", (line,)*(3*n-7)+(bow,)*6+(rider,)*n),
                    ("dart", (line,)*(3*n-7)+(dart,)*6+(rider,)*n),
                    ("foot", (line,)*(3*n+8)+(rider,)*(n-4)),
                ):
                    if s.cost(troops) != n*300:
                        raise ValueError("reserve budget mismatch")
                    b = s.Battle(attack, seed, force, (tower, tower, s.BARRACKS)+troops,
                                 response="hunt", gap=gap, facing=facing, width=width)
                    groups.append((variant, n*300, b))
            tiles = tuple(sorted({(x, y) for _, _, b in groups for _, _, x, y in b.slots()}))
            for variant, budget, b in groups:
                for seat in (1, 2):
                    yield dict(variant=variant, budget=budget), replace(b, footprint=tiles, seat=seat)


def upgraded(panel):
    """Hold the attacking column, guard count, price and epoch fixed and vary each equipment choice."""
    seed, gaps, width, facing = AGES[panel]
    for gap in gaps:
        groups = []
        for n in (8, 10):
            for line, bow, rider, tower in product(*UPGRADES.values()):
                troops = (line, line, bow, rider)*n
                if s.cost(troops) != n*310 or s.cost((tower,)) != 175:
                    raise ValueError("guard budget changed")
                b = s.Battle("column", seed, relief.COLUMN, (tower, tower, s.BARRACKS)+troops,
                             response="hunt", gap=gap, facing=facing, width=width, start_epoch=5)
                groups.append((dict(line=line, missile=bow, cavalry=rider, tower=tower), b))
        tiles = tuple(sorted({(x, y) for _, b in groups for _, _, x, y in b.slots()}))
        for factors, b in groups:
            for seat in (1, 2):
                yield factors, replace(b, footprint=tiles, seat=seat)


def schedule(panel):
    seed, gaps, width, facing = PANELS[panel]
    for attack, force in ATTACKS.items():
        for gap in gaps:
            cases = []
            for n in (8, 10):
                for line, missile, rider in product(*AXES.values()):
                    roster = (line, line, missile, rider)*n
                    if s.cost(roster) != 310*n:
                        raise ValueError("mixed guard prices changed")
                    cases.append(s.Battle(attack, seed, force, (s.TOWER, s.TOWER, s.BARRACKS)+roster,
                                          response="hunt", gap=gap, facing=facing, width=width))
            # A change of force size should leave the ground and aiming line in place.
            tiles = tuple(sorted({(x, y) for b in cases for _, _, x, y in b.slots()}))
            for battle in cases:
                for seat in (1, 2):
                    yield replace(battle, footprint=tiles, seat=seat)


def factors(battle):
    guard = battle.defense[3:]
    line, second, missile, rider = guard[:4]
    values = dict(line=line, missile=missile, cavalry=rider)
    if (any(v not in AXES[k] for k, v in values.items()) or line != second
            or guard != guard[:4]*(len(guard)//4)):
        raise ValueError("unexpected guard composition")
    return values


def entries(panel):
    if panel in RESERVES:
        yield from reserve_cases(panel)
    elif panel in AGES:
        yield from upgraded(panel)
    else:
        for b in schedule(panel):
            yield factors(b), b


def fights(panel, root):
    metadata, cases = zip(*entries(panel))
    actual = [s.Battle.read(v) for v in json.loads((root/"cases.json").read_text())]
    if tuple(actual) != cases or json.loads((root/"setup.json").read_text())["seconds"] != SECONDS:
        raise ValueError("different army, field or duration")
    rows = score.score(root, quiet=True)
    return [dict(panel=panel, **meta) | row for meta, row in zip(metadata, rows, strict=True)]


def pairs(rows, axis, axes=AXES):
    """Pair by identical field, size, attack and all other unit choices."""
    games = defaultdict(dict)
    for r in rows:
        key = tuple(r[k] for k in ("panel", "seed", "label", "gap", "seat", "guards", "site",
                                   "attacking", "defense", "facing", "width", "epoch", *axes) if k != axis)
        if r[axis] in games[key]:
            raise ValueError("duplicate defender option")
        games[key][r[axis]] = r
    a, b = axes[axis]
    for options in games.values():
        if set(options) != {a, b}:
            raise ValueError("unmatched defender option")
        yield options[a], options[b]


def difference(panel, attack, axis, old, new, cases):
    if not cases:
        raise ValueError("missing attack formation")
    gain = [a["total_net"]-b["total_net"] for a, b in cases]
    totals = {}
    for k in ("guns_lost", "lost", "guards_lost", "towers_down", "rear_kill", "total_net"):
        totals[k+"_a"] = sum(a[k] for a, _ in cases)
        totals[k+"_b"] = sum(b[k] for _, b in cases)
    return dict(panel=panel, attack=attack, axis=axis, original=old, replacement=new,
                pairs=len(gain), gain=sum(gain), mean_gain=round(sum(gain)/len(gain), 2),
                median_gain=median(gain), better=sum(n > 0 for n in gain),
                worse=sum(n < 0 for n in gain), **totals)


def report(games):
    if len(games) != 128:
        raise ValueError("incomplete guard panel")
    panel = games[0]["panel"]
    if panel not in PANELS | RESERVES | AGES or any(r["panel"] != panel for r in games):
        raise ValueError("unknown or mixed guard panel")
    if panel in RESERVES:
        grouped = defaultdict(dict)
        for r in games:
            key = tuple(r[k] for k in ("label", "seed", "gap", "seat", "budget", "site", "attacking",
                                        "defense", "facing", "width", "epoch"))
            if r["variant"] in grouped[key]:
                raise ValueError("duplicate reserve")
            grouped[key][r["variant"]] = r
        if any(set(g) != {"standing", "bow", "dart", "foot"} for g in grouped.values()):
            raise ValueError("unmatched reserve")
        for attack in ("battery", "heavy", "mounted", "column"):
            for new in ("bow", "dart", "foot"):
                cases = [(g["standing"], g[new]) for key, g in grouped.items() if key[0] == attack]
                if len(cases) != 8:
                    raise ValueError("incomplete reserve panel")
                yield difference(panel, attack, "variant", "standing", new, cases)
    elif panel in AGES:
        if any(r["label"] != "column" or r["epoch"] != 5 for r in games):
            raise ValueError("expected a Middle Age column")
        for axis, (old, new) in UPGRADES.items():
            yield difference(panel, "column", axis, old, new, list(pairs(games, axis, UPGRADES)))
    else:
        for axis, (old, new) in AXES.items():
            for attack in ATTACKS:
                cases = list(pairs([r for r in games if r["label"] == attack], axis))
                if len(cases) != 32:
                    raise ValueError("incomplete guard comparison")
                yield difference(panel, attack, axis, old, new, cases)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("panel", choices=PANELS | RESERVES | AGES)
    sub = parser.add_subparsers(dest="mode", required=True)
    prepare = sub.add_parser("prepare")
    prepare.add_argument("output", type=Path)
    verify = sub.add_parser("report")
    verify.add_argument("root", type=Path)
    verify.add_argument("games", type=Path)
    verify.add_argument("effects", type=Path)
    args = parser.parse_args()
    if args.mode == "prepare":
        args.output.write_text(json.dumps([b.record() for _, b in entries(args.panel)], indent=2)+"\n")
        print(f"Use --seconds {SECONDS}")
    else:
        rows = fights(args.panel, args.root)
        summary = list(report(rows))
        score.csv_file(args.games, rows)
        score.csv_file(args.effects, summary)
        print(len(rows), "engagements,", len(summary), "comparisons")


if __name__ == "__main__":
    main()
