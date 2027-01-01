"""Compare Dark Age answers to mounted archers in the same two positions."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import spear_support as support

s = support.s
CART = support.CHARIOT


def defenders():
    yield "phalanx", (s.PIKE,) * 28
    yield "line", (s.PIKE,) * 14 + (s.CATAPHRACT,) * 7
    yield "bows", (s.PIKE,) * 14 + (s.COMPOSITE,) * 12
    yield "bow", (s.COMPOSITE,) * 24
    yield "riders", (s.CATAPHRACT,) * 14
    yield "mixed", (s.PIKE,) * 8 + (s.CATAPHRACT,) * 3 + (s.COMPOSITE,) * 12
    yield "heavy", (s.PIKE,) * 8 + (s.CATAPHRACT,) * 10
    yield "archers", (s.CATAPHRACT,) * 7 + (s.COMPOSITE,) * 12


def attackers():
    yield "chariots", (CART,) * 16
    yield "shooters", (CART,) * 10 + (s.COMPOSITE,) * 9
    yield "screen", (s.PIKE,) * 7 + (CART,) * 8 + (s.COMPOSITE,) * 6
    yield "spears", (s.PIKE,) * 14 + (s.COMPOSITE,) * 12


SIMPLE = "arch03_simple_bowman"


def replacements():
    # Compare the current proportions with two affordable responses.
    # Keep the same positions and prices on both sides of the bow upgrade.
    for label, bow in (("simple", SIMPLE), ("composite", s.COMPOSITE)):
        for name, foot, riders, bows in (("base", 13, 4, 6), ("mounted", 5, 8, 6), ("screen", 4, 5, 12)):
            yield f"{label}_{name}", (s.PIKE,) * foot + (s.CATAPHRACT,) * riders + (bow,) * bows


def raiders():
    yield "simple", (SIMPLE,) * 24
    yield "composite", (s.COMPOSITE,) * 24
    yield "chariots", (CART,) * 16
    yield "ranged", (CART,) * 4 + (s.COMPOSITE,) * 18
    yield "guard", (s.CATAPHRACT,) * 7 + (s.COMPOSITE,) * 12
    yield "spears", (s.PIKE,) * 14 + (s.COMPOSITE,) * 12


def standing_lines():
    for label, bow in (("simple", SIMPLE), ("composite", s.COMPOSITE)):
        for name, foot, riders, bows in (("base", 13, 4, 6), ("mixed", 8, 3, 12)):
            yield f"{label}_{name}", (s.PIKE,) * foot + (s.CATAPHRACT,) * riders + (bow,) * bows


def field_lines():
    """The 36 non-siege places of a fully funded Dark Age force and equal-cost alternatives."""
    for label, bow in (("simple", SIMPLE), ("composite", s.COMPOSITE)):
        for name, foot, riders, bows in (
            ("base", 20, 8, 8), ("mounted", 12, 12, 8), ("screen", 13, 8, 14), ("mixed", 9, 10, 14)
        ):
            yield f"{label}_{name}", (s.PIKE,) * foot + (s.CATAPHRACT,) * riders + (bow,) * bows


def field_raids(controls):
    # Match the exact list price of the current standing army. At this
    # price a pure single-class raid would leave some of the budget idle.
    yield "simple", (s.PIKE,) + (SIMPLE,) * 38
    yield "composite", (s.PIKE,) + (s.COMPOSITE,) * 38
    yield "chariots", (s.PIKE,) + (CART,) * 24 + (s.COMPOSITE,) * 2
    yield "ranged", (s.PIKE,) + (CART,) * 16 + (s.COMPOSITE,) * 14
    yield "guard", (s.PIKE,) * 9 + (s.CATAPHRACT,) * 10 + (s.COMPOSITE,) * 14
    yield "standard", (s.PIKE,) * 20 + (s.CATAPHRACT,) * 8 + (s.COMPOSITE,) * 8
    if controls:
        yield "spear", (s.PIKE,) * 36 + (s.COMPOSITE,) * 8
        yield "mixed", (s.PIKE,) * 22 + (s.PILUM,) * 20
        yield "horse", (s.PIKE,) * 5 + (s.CATAPHRACT,) * 19 + (s.COMPOSITE,) * 2


def battles(seeds, *, controls=False, refill=False, standing=False, field=False):
    if field:
        lineup, opponents = field_lines, list(field_raids(controls))
    else:
        lineup = standing_lines if standing else replacements if refill else defenders
        opponents = list(raiders() if refill or standing else attackers())
        if standing:
            opponents.extend((name, team) for name, team in attackers() if name in ("screen", "shooters"))
        if controls:
            opponents.extend(support.enemies(4))
    for seed in seeds:
        cases = []
        for response, troops in lineup():
            attacks = [(f"{kind}-{response}", team) for kind, team in opponents]
            cases.extend(support.line.deployment(seed, 4, "defend", "groups", troops, attacks))
        # Reserve the same open ground for every lineup on this seed.
        tiles = tuple(sorted({tile for case in cases for tile in case.footprint}))
        for case in cases:
            yield replace(case, footprint=tiles)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--seeds", type=int, nargs="+", required=True)
    parser.add_argument("--controls", action="store_true", help="include spearmen, Pilum and Cataphract armies")
    panel = parser.add_mutually_exclusive_group()
    panel.add_argument("--refill", action="store_true", help="compare paid replacements with both bow classes")
    panel.add_argument("--standing", action="store_true", help="compare the two standing armies against the same raids")
    panel.add_argument("--field", action="store_true", help="compare the full non-siege force at a price of 2,720")
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        parser.error("duplicate seed")
    cases = [case.record() for case in battles(args.seeds, controls=args.controls, refill=args.refill,
                                               standing=args.standing, field=args.field)]
    with args.output.open("x") as stream:
        json.dump(cases, stream)
    print(len(cases), "encounters")


if __name__ == "__main__":
    main()
