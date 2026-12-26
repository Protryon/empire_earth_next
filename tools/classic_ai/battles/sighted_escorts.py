"""Test purchases chosen from sightings at order time against the first defenders encountered."""
import argparse
from collections import Counter
import csv
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reserve_choice as reserve
import scenarios as s
import score

CLASSES = {
    3: (s.PIKE, s.SWORD, s.BOW, s.JAVELIN),
    4: (s.PIKE, s.BARBARIAN, s.COMPOSITE, s.PILUM),
    5: (s.PIKEMAN, "inf06_longsword", s.LONGBOW, s.PILUM),
}
ARMS = ("spear", "sword", "bow", "dart")
SIGHTS = ("now", "half", "two", "five", "contact")


def counts(spec):
    result = Counter()
    for item in spec.split():
        unit, n = item.split(":")
        if unit in result or not unit or int(n) < 1:
            raise ValueError("ambiguous tally")
        result[unit] = int(n)
    return result


def options(era):
    for label, unit in zip(ARMS, CLASSES[era], strict=True):
        number, extra = divmod(420, s.cost([unit]))
        if not number or extra:
            raise ValueError("expected equal reinforcement prices")
        yield label, (unit,)*number


def pick(era, enemy):
    """Only the paid batch and the sighting enter this comparison."""
    if not enemy:
        return "spear"

    def rating(extra):
        troops = Counter(extra)
        hp, power, delay = reserve.projection(troops, enemy)
        other, incoming, wait = reserve.projection(enemy, troops)
        return (hp/incoming+wait)/(other/power+delay)

    return max(options(era), key=lambda pair: rating(pair[1]))[0]


def schedule(rows):
    seen = set()
    for row in rows:
        seed, seat, group, era = (int(row[k]) for k in ("seed", "seat", "group", "era"))
        key = seed, seat, group
        if key in seen:
            raise ValueError("duplicate march")
        seen.add(key)
        if seat not in (1, 2) or group < 1:
            raise ValueError("invalid march identity")
        if bool(row["contact_ms"]) != bool(row["contact"]):
            raise ValueError("incomplete contact")
        if era not in CLASSES:
            continue
        team = tuple(row["party"].split())
        if (len(team) != int(row["units"]) or sum(u in s.GUNS for u in team) != int(row["guns"])
                or not 0 <= int(row["requested_ms"]) <= int(row["march_ms"])):
            raise ValueError("invalid departure")
        if not int(row["guns"]) or not row["contact"]:
            continue
        guards = tuple(counts(row["contact"]).elements())
        if len(guards) < 3 or int(row["contact_ms"]) < int(row["march_ms"]):
            raise ValueError("invalid contact")
        if len(team)+7 > s.MAX_SIDE or len(guards)+3 > s.MAX_SIDE:
            continue
        choice = {col: pick(era, counts(row[col])) for col in SIGHTS}
        base = dict(seed=seed, owner=seat, group=group, era=era,
                    age_ms=int(row["contact_ms"])-int(row["requested_ms"]),
                    units=len(team), guns=int(row["guns"]), **choice)
        level = max(era, *(s.EPOCHS.index(s.objects()[u]["mEpoch"]) for u in team+guards))
        tower = s.TOWERS[0 if level < 5 else 1 if level < 7 else 2]
        for layout, gap, width in ((2357, 16, 10), (2371, 20, 8)):
            for side in (1, 2):
                position = []
                defense = (tower, tower, s.BARRACKS)+guards
                for arm, extra in options(era):
                    label = f"scout{seed}_{seat}_{group}_{arm}"
                    battle = s.Battle(label, layout, team+extra, defense, width=width, gap=gap, seat=side,
                                      start_epoch=level, response="hunt")
                    position.append((arm, battle))
                tiles = tuple(sorted({(x, y) for _, b in position for _, _, x, y in b.slots()}))
                for arm, b in position:
                    yield dict(base, layout=layout, side=side, arm=arm), replace(b, footprint=tiles)


def verify(source, entries):
    setup = json.loads((source/"setup.json").read_text())
    actual = [s.Battle.read(row) for row in json.loads((source/"cases.json").read_text())]
    if not entries or setup["seconds"] != 420 or [b for _, b in entries] != actual:
        raise ValueError("expected the complete scouting schedule")
    outcomes = score.score(source, quiet=True)
    for i, ((meta, b), result) in enumerate(zip(entries, outcomes, strict=True)):
        opening = outcomes[i-i%len(ARMS)]
        if (result["site"], result["start"]) != (opening["site"], opening["start"]):
            raise ValueError("unequal spending or terrain")
        yield dict(meta, **{k: result[k] for k in (
            "site", "epoch", "guards", "start", "lost", "guards_lost", "towers_down", "rear_kill",
            "guns_lost", "own_cost", "guards_cost", "structures_cost", "military_net", "total_net")})


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("sightings", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--report", type=Path)
    args = p.parse_args()
    with args.sightings.open(newline="") as f:
        entries = list(schedule(csv.DictReader(f)))
    if not entries:
        p.error("no eligible deployments")
    if args.report:
        score.csv_file(args.out, list(verify(args.report, entries)))
    else:
        args.out.write_text(json.dumps([b.record() for _, b in entries], indent=2)+"\n")


if __name__ == "__main__":
    main()
