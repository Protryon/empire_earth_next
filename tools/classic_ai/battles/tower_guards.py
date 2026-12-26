"""Hold the guard price fixed and compare the second purchase for a siege column."""
import argparse
from collections import Counter
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tower_budget as relief
from reserve_choice import projection

s = relief.s
ORDERS = ("guns", "mixed", "swordsGun", "pikesGun")
DEFENSES = ("cavalry", "swords", "spears", "archers")
BLENDS = ("bowSword", "bowPike", "bowRide", "both", "horseSword", "horsePike")


def options(blended):
    if blended:
        return BLENDS, ORDERS[2:], ((2293, 14, 10), (2333, 18, 8))
    return DEFENSES, ORDERS, ((2237, 16, 9), (2273, 20, 7))


def cases(blended=False):
    names, orders, layouts = options(blended)
    for original, party in relief.ROSTERS.items():
        tower, (sword, pike, bow, _), (_, swords, pikes, ram, gun) = relief.reinforcements(original)
        horse = s.KNIGHT if gun == (s.TREBUCHET,) else s.LANCER
        guards = ((horse,)*7, (sword,)*14, (pike,)*14, (bow,)*12)
        choices = (gun*2, ram+gun, swords+gun, pikes+gun)
        if blended:
            guards = ((sword,)*7+(bow,)*6, (pike,)*7+(bow,)*6, (horse,)*3+(sword,)+(bow,)*6,
                      (sword, pike)*7, (horse,)*4+(sword,)*6, (horse,)*4+(pike,)*6)
            choices = choices[2:]
        if {s.cost(extra) for extra in choices} != {600} or {s.cost(team) for team in guards} != {840}:
            raise ValueError("expected equal prices for purchases and for guards")
        for towers in (1, 2):
            for seed, gap, width in layouts:
                for seat in (1, 2):
                    group = []
                    for guard_type, team in zip(names, guards, strict=True):
                        defense = (tower,)*towers + (s.BARRACKS,) + team
                        for order, extra in zip(orders, choices, strict=True):
                            group.append(s.Battle(f"guard{original}_{guard_type}_{order}", seed,
                                                  party+extra, defense, width=width, gap=gap,
                                                  seat=seat, response="hunt"))
                    footprint = tuple(sorted({(x, y) for b in group for _, _, x, y in b.slots()}))
                    for battle in group:
                        yield replace(battle, footprint=footprint)


def rating(battle):
    """Predict mobile combat before reading the report. Include all attackers."""
    own = Counter(battle.attack)
    enemy = Counter(u for u in battle.defense if u not in s.BUILDINGS)
    hp, power, delay = projection(own, enemy)
    other, incoming, wait = projection(enemy, own)
    return (hp/incoming + wait) / (other/power + delay)


def choices(battles, width):
    for i in range(0, len(battles), width):
        scores = [rating(b) for b in battles[i:i+width]]
        if len(scores) != width:
            raise ValueError("missing escort option")
        best = scores.index(max(scores))
        for j, score in enumerate(scores):
            yield round(score, 6), int(j == best)


def verify(source, blended=False):
    setup = json.loads((source/"setup.json").read_text())
    actual = [s.Battle.read(row) for row in json.loads((source/"cases.json").read_text())]
    if setup["seconds"] != 420 or actual != list(cases(blended)):
        raise ValueError("expected all matched guard formations and both layouts")
    names, orders, _ = options(blended)
    span = len(orders)*len(names)
    estimates = list(choices(actual, len(orders)))
    records = relief.score.score(source, quiet=True)
    for i, (battle, (estimate, picked), result) in enumerate(zip(actual, estimates, records, strict=True)):
        label, defense, order = battle.label.split("_")
        original = int(label.removeprefix("guard"))
        if result["site"] != records[i-i%span]["site"]:
            raise ValueError("battlefield changed with the guard or the purchase")
        if result["start"] != 600+s.cost(relief.ROSTERS[original]):
            raise ValueError("reinforcement price changed")
        yield dict(formation=original, defense=defense, arm=order, rating=estimate, picked=picked,
                   **{k: result[k] for k in (
                       "seed", "epoch", "seat", "gap", "width", "site", "guards", "towers", "men",
                       "start", "lost", "guards_lost", "towers_down", "towers_ms", "rear_kill",
                       "wiped_ms", "guns_lost", "own_cost", "guards_cost", "structures_cost",
                       "military_net", "total_net")})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--report", type=Path)
    parser.add_argument("--blended", action="store_true")
    args = parser.parse_args()
    if args.report:
        relief.score.csv_file(args.out, list(verify(args.report, args.blended)))
    else:
        args.out.write_text(json.dumps([b.record() for b in cases(args.blended)], indent=2)+"\n")


if __name__ == "__main__":
    main()
