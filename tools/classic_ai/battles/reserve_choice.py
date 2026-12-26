"""Pick an equal-price reserve before a battle, then score it against every alternative."""
import argparse
from collections import Counter, defaultdict
import csv
from functools import cache
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import guard_mix as guards
import scenarios as s
import score

# Different enemy compositions, maps and frontages from guard_mix.reserve_cases.
FIELDS = {"west": (2153, (14,), 8, -1), "east": (2179, (18,), 11, 1)}
BRONZE = (s.TOWER, s.PIKE, s.LANCER, s.BOW, s.JAVELIN)
MIDDLE = (s.TOWERS[1], s.PIKEMAN, s.KNIGHT, s.LONGBOW, s.PILUM)
ASSAULTS = (
    ("swords", (s.GUN,)*5+(s.SWORD,)*22+(s.BOW,)*8, *BRONZE),
    ("mixed", (s.GUN,)*4+(s.PIKE,)*18+(s.JAVELIN,)*10+(s.LANCER,)*4, *BRONZE),
    ("riders", (s.GUN,)*3+(s.LANCER,)*10+(s.HORSE,)*5+(s.BOW,)*8, *BRONZE),
    ("chariots", (s.GUN,)*5+("arch04_chariot_archer",)*10+(s.PIKE,)*12, *BRONZE),
    ("longbows", (s.TREBUCHET,)*5+(s.PIKEMAN,)*20+(s.LONGBOW,)*10, *MIDDLE),
    ("knights", (s.TREBUCHET,)*4+(s.KNIGHT,)*10+(s.PIKEMAN,)*10+(s.LONGBOW,)*6, *MIDDLE),
)


@cache
def weapons():
    return s.read_table(s.exchange.TREE.with_name("dbweapontohit.csv"))


@cache
def rate(source, target):
    """Direct hits per second in HP. Assume level ground, no upgrades or special powers."""
    pair = s.matchup(source, target)
    attack = pair["attack"]
    column = weapons()[pair["weapon"]]["row"]
    row = weapons()[s.objects()[target]["mWeapon"]]
    percent = pair["family_pct"] * int(row[f"mPercents[{column}]"])
    if not attack or not percent:
        return 0.0
    hit = max(1, round(attack*percent / 10_000 - pair["armor"]))
    return hit / pair["reload_s"]


def projection(own, other):
    """Return total HP, expected damage per second, and seconds to reach the enemy."""
    reach = max(float(s.objects()[v]["mRange"]) for v in other)
    hp, damage, approach = 0, 0.0, 0.0
    for u, count in own.items():
        unit = s.objects()[u]
        hp += count * int(unit["mHitPoints"])
        # Average over the enemies this class can actually hit.
        targets = sum(n for v, n in other.items() if rate(u, v))
        if not targets:
            continue
        power = count * sum(n * rate(u, v) for v, n in other.items()) / targets
        damage += power
        approach += power * max(0, reach-float(unit["mRange"])) / float(unit["mMaxVelocity"])
    if damage <= 0:
        raise ValueError("one force cannot engage")
    return hp, damage, approach / damage


def estimate(battle, observed=None):
    """Relative survival time of the mobile forces. Fixed defenses stay in the simulation."""
    if battle.defense[:3] not in ((t, t, s.BARRACKS) for t in s.TOWERS):
        raise ValueError("expected two identical towers and a barracks")
    own = Counter(battle.defense[3:])
    enemy = Counter(battle.attack if observed is None else observed)
    hp, dealt, close = projection(own, enemy)
    target, taken, wait = projection(enemy, own)
    return (hp / taken + wait) / (target / dealt + close)


def cases():
    for panel, field in FIELDS.items():
        for meta, battle in guards.guard_cases(field, ASSAULTS):
            yield dict(panel=panel, **meta), battle


def plans(entries, sight=None):
    """Decide using only the two rosters. Break ties in favor of the first option."""
    by_field = defaultdict(list)
    choices = []
    for meta, battle in entries:
        if meta["budget"] != s.cost(battle.defense[3:]):
            raise ValueError("different reserve budget")
        key = (meta["panel"], battle.label, battle.seed, battle.gap, battle.width, battle.facing,
               battle.seat, meta["budget"], battle.attack, battle.defense[:3], battle.footprint)
        group = by_field[key]
        row = dict(meta, rating=estimate(battle, sight(battle) if sight else None))
        group.append(row)
        choices.append(row)
    for rows in by_field.values():
        if [r["variant"] for r in rows] != ["standing", "bow", "dart", "foot"]:
            raise ValueError("missing, reordered or repeated alternative")
        best = max(rows, key=lambda row: row["rating"])
        for row in rows:
            row["picked"] = int(row is best)
            row["rating"] = round(row["rating"], 6)
    return choices


def results(entries, games):
    """Require matching metadata for every outcome, including historical CSV input."""
    for (meta, battle), choice, row in zip(entries, plans(entries), games, strict=True):
        expected = dict(label=battle.label, seed=battle.seed, gap=battle.gap, width=battle.width,
                        facing=battle.facing, epoch=battle.epoch, seat=battle.seat,
                        guards=len(battle.defense)-3, defense=s.cost(battle.defense))
        if any(str(row[k]) != str(v) for k, v in expected.items()):
            raise ValueError("encounter mismatch")
        if any(k in row and str(row[k]) != str(v) for k, v in meta.items()):
            raise ValueError("different guard options")
        yield dict(**expected, **choice, guns_lost=int(row["guns_lost"]), towers_down=int(row["towers_down"]),
                   guards_lost=int(row["guards_lost"]), military=-int(row["military_net"]),
                   exchange=-int(row["total_net"]))


def checked(root, entries):
    actual = [s.Battle.read(row) for row in json.loads((root/"cases.json").read_text())]
    if actual != [b for _, b in entries]:
        raise ValueError("assault schedule changed")
    if json.loads((root/"setup.json").read_text())["seconds"] != guards.SECONDS:
        raise ValueError("different horizon")
    return score.score(root, quiet=True)


def report(root, archive):
    entries = list(cases())
    with archive.open() as f:
        old = [row for row in csv.DictReader(f) if row["panel"] in guards.RESERVES]
    original = [(dict(panel=panel, **meta), b) for panel in guards.RESERVES for meta, b in guards.entries(panel)]
    yield from results(original, old)
    yield from results(entries, checked(root, entries))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest="mode", required=True)
    prepare = modes.add_parser("prepare")
    prepare.add_argument("schedule", type=Path)
    prepare.add_argument("decisions", type=Path)
    compare = modes.add_parser("report")
    compare.add_argument("root", type=Path)
    compare.add_argument("archive", type=Path)
    compare.add_argument("decisions", type=Path)
    compare.add_argument("out", type=Path)
    args = parser.parse_args()
    entries = list(cases())
    if args.mode == "prepare":
        args.schedule.write_text(json.dumps([b.record() for _, b in entries], indent=2)+"\n")
        args.decisions.write_text(json.dumps(plans(entries), indent=2)+"\n")
        return
    if json.loads(args.decisions.read_text()) != plans(entries):
        raise ValueError("estimates changed since the schedule was prepared")
    score.csv_file(args.out, list(report(args.root, args.archive)))


if __name__ == "__main__":
    main()
