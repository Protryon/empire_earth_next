"""Test the same 36 raiders with equal-price replacements in the same slots."""

import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_contact as raid
import scenarios as s
import score

MOUNTED = raid.PARTIES["mounted"]
FOOT = MOUNTED.index(raid.V)
HORSE = MOUNTED.index(raid.C)


def selected(foot, horse, alternate=False):
    """Use alternating positions within each line for a mixed roster."""
    troops = []
    pending = {raid.V: True, raid.C: True}
    for unit in MOUNTED:
        if unit in pending:
            candidate = foot if unit == raid.V else horse
            troops.append(candidate if pending[unit] else unit)
            if alternate:
                pending[unit] = not pending[unit]
        else:
            troops.append(unit)
    if s.cost(troops) != s.cost(MOUNTED):
        raise ValueError("replacement changes total list price")
    return tuple(troops)


def follow_up():
    """Try ranged guards, swords and screens on two new fields."""
    guards = {
        "bows": (s.LONGBOW,),
        "riders": (raid.A,),
        "swords": ("inf06_longsword",),
        "vikings": (raid.V,),
        "screen": (s.PIKEMAN, s.LONGBOW),
        "mobile": (s.KNIGHT, raid.A, s.LONGBOW),
    }
    options = [selected(foot, horse) for foot in (raid.V, s.LONGBOW)
               for horse in (raid.C, s.KNIGHT)]
    options.append(selected(s.LONGBOW, s.KNIGHT, alternate=True))
    for label, pattern in guards.items():
        for count in (24, 36):
            defenders = pattern * (count // len(pattern)) + ("citizen",) * 6
            for seat, seed, gap, width in ((1, 2345, 16, 9), (2, 2368, 18, 12)):
                for troops in options:
                    yield s.Battle(f"guard_{label}_{count}", seed, troops, defenders,
                                   gap=gap, width=width, response="hunt", seat=seat,
                                   facing=1 if seat == 1 else -1, start_epoch=5,
                                   raid=True, retreat_tiles=18)


def mixed_guards():
    """Change the mix behind a screen, including older troops and artillery."""
    sword = "inf06_longsword"
    guards = {
        "foot": (s.PIKEMAN, sword, raid.V, s.LONGBOW),
        "charge": (s.KNIGHT, raid.C, s.LANCER, raid.A),
        "column": (s.TREBUCHET, s.PIKEMAN, s.PIKEMAN, s.LONGBOW),
        "heavy": (raid.C, raid.C, sword, raid.V),
        "wing": (s.KNIGHT, raid.A, s.LONGBOW, raid.A),
        "barrage": (s.LONGBOW, s.COMPOSITE, s.PIKEMAN, s.LONGBOW),
        "skirmish": (raid.C, s.LONGBOW, s.PIKEMAN, raid.A),
        "shelter": (s.LONGBOW, s.LONGBOW, s.PIKEMAN, sword),
    }
    options = [MOUNTED, selected(s.LONGBOW, raid.C), selected(s.LONGBOW, s.KNIGHT),
               selected(s.LONGBOW, s.KNIGHT, alternate=True)]
    for label, pattern in guards.items():
        for count in (28, 40):
            defenders = pattern * (count // len(pattern)) + ("citizen",) * 6
            for seat, seed, gap, width in ((1, 3517, 20, 10), (2, 3580, 16, 8)):
                for troops in options:
                    yield s.Battle(f"mixed_{label}_{count}", seed, troops, defenders,
                                   gap=gap, width=width, response="hunt", seat=seat,
                                   facing=1 if seat == 1 else -1, start_epoch=5,
                                   raid=True, retreat_tiles=18)


def last_slots(foot=0, horse=0):
    """Substitute available reserves for the last soldiers on each line."""
    troops = list(MOUNTED)
    for unit, count, new in ((raid.V, foot, s.LONGBOW), (raid.C, horse, s.KNIGHT)):
        positions = [i for i, old in enumerate(troops) if old == unit]
        if not 0 <= count <= len(positions):
            raise ValueError("replacement exceeds line")
        for i in positions[len(positions)-count:]:
            troops[i] = new
    if s.cost(troops) != s.cost(MOUNTED):
        raise ValueError("changed list price")
    return tuple(troops)


def reserves():
    """Keep the same defenses and test smaller substitutions on fresh fields."""
    for b in mixed_guards():
        if b.attack != MOUNTED:
            continue
        for foot, horse in ((0, 0), (2, 0), (0, 2), (7, 0)):
            yield replace(b, attack=last_slots(foot, horse), seed=b.seed+811,
                          label=b.label.replace("mixed_", "reserve_"))


def schedule(extended=False, mixed=False, reserve=False):
    """Change one or both lines. Keep the Pikemen and lone Longbow."""
    if reserve:
        return list(reserves())
    if mixed:
        return list(mixed_guards())
    if extended:
        return list(follow_up())
    cases = []
    for old in raid.panel():
        if old.attack != MOUNTED:
            continue
        for foot in (raid.V, s.COMPOSITE, s.LONGBOW):
            for horse in (s.CATAPHRACT, s.KNIGHT):
                troops = selected(foot, horse)
                cases.append(replace(old, attack=troops, retreat_tiles=18))
    return cases


def compare(root, extended=False, mixed=False, reserve=False):
    cases = schedule(extended, mixed, reserve)
    actual = [s.Battle.read(row) for row in json.loads((root / "cases.json").read_text())]
    setup = json.loads((root / "setup.json").read_text())
    if actual != cases or setup["seconds"] != raid.SECONDS:
        raise ValueError("unexpected raid roster schedule or time limit")
    records = score.score(root, quiet=True)
    for i, (b, row) in enumerate(zip(cases, records, strict=True)):
        lines = (root / f"{i:05d}" / "trace").read_text().splitlines()
        result = raid.withdrawal(lines, b.seat, len(b.attack))
        if result["recalled_ms"] is not None:
            raise ValueError("unexpected change to the raid controller")
        foot, horse = b.attack.count(raid.V), b.attack.count(raid.C)
        row.update(result, foot="mixed" if 0 < foot < 14 else b.attack[FOOT],
                   horse="mixed" if 0 < horse < 14 else b.attack[HORSE], price=s.cost(b.attack))
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--score", type=Path)
    panels = parser.add_mutually_exclusive_group()
    panels.add_argument("--extended", action="store_true", help="use the ranged and sword defenses")
    panels.add_argument("--mixed", action="store_true", help="use new formations with mixed defenders")
    panels.add_argument("--reserve", action="store_true", help="replace just the last two or seven soldiers")
    args = parser.parse_args()
    if args.score:
        score.csv_file(args.out, compare(args.score, args.extended, args.mixed, args.reserve))
    else:
        args.out.write_text(json.dumps([g.record() for g in schedule(args.extended, args.mixed, args.reserve)]))


if __name__ == "__main__":
    main()
