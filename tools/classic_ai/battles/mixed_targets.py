"""Write equal-cost mixed land battles from Copper through the Middle Ages."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import line_support as line

s = line.s
ROSTERS = {
    2: ("inf02_spearman", "inf03_maceman", s.HORSE, s.BOW),
    3: (s.PIKE, s.SWORD, s.LANCER, s.BOW),
    4: (s.PILUM, s.BARBARIAN, s.CATAPHRACT, s.COMPOSITE),
    5: (s.PIKEMAN, "inf06_longsword", s.KNIGHT, s.LONGBOW),
}


def army(name):
    amount, remainder = divmod(840, s.cost([name]))
    if remainder or not amount:
        raise ValueError(f"update the equal-budget schedule for {name}")
    return (name,) * amount


def forces(age):
    spear, sword, rider, bow = map(army, ROSTERS[age])
    return {"flank": spear + rider, "range": sword + bow, "charge": rider + bow, "foot": spear + sword}


def battles(seeds):
    for seed in seeds:
        for reaction in ("defend", "classic"):
            for age in ROSTERS:
                teams = forces(age)
                for defense, units in teams.items():
                    attacks = [(f"{defense}-{label}", team) for label, team in teams.items()]
                    yield from line.deployment(seed, age, reaction, "groups", units, attacks)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--seeds", type=int, nargs="+", required=True)
    args = parser.parse_args()
    if len(args.seeds) != len(set(args.seeds)):
        parser.error("duplicate seed")
    cases = [b.record() for b in battles(args.seeds)]
    with args.output.open("x") as f:
        json.dump(cases, f)
    print(len(cases), "encounters")


if __name__ == "__main__":
    main()
