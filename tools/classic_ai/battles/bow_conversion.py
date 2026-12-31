"""Compare keeping a foot bow line, upgrading it or training two more bowmen."""
import argparse
import csv
from dataclasses import replace
import json
from pathlib import Path
import random
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scenarios as s


def rosters(count, middle, reinforce=False):
    line = (s.PIKE,) * count
    before, after = (s.COMPOSITE, s.LONGBOW) if middle else (s.BOW, s.COMPOSITE)
    choices = dict(keep=line + (before,) * count, upgrade=line + (after,) * count,
                   recruit=line + (before,) * (count + 2))
    if middle:
        pikes = (s.PIKEMAN,) * count
        choices.update(pike=pikes + (before,) * count, both=pikes + (after,) * count)
        if reinforce:
            # Both upgrades cost 270. Four Composite Bowmen cost 280.
            return dict(keep=choices["keep"], both=choices["both"], four=line + (before,) * (count + 4))
    elif reinforce:
        raise ValueError("the four-bow comparison requires the Middle Ages")
    return choices


def formations(seed, count, threat, response="defend", middle=False, reinforce=False):
    """Share the enemy formation, facing and map footprint across all choices."""
    attackers = {
        "bows": (s.PIKE,) * count + (s.COMPOSITE,) * count,
        "long": (s.PIKEMAN,) * count + (s.LONGBOW,) * count,
        "charge": ((s.KNIGHT if middle else s.CATAPHRACT),) * count,
    }
    rng = random.Random(seed)
    gap = rng.randrange(12, 23, 2)
    facing = rng.choice((-1, 1))
    width = rng.randrange(5, 13)
    group = [s.Battle(f"{threat}-{count}-{order}", seed, attackers[threat], team,
                      start_epoch=5 if middle or threat == "long" else 4, response=response,
                      gap=gap, width=width, facing=facing)
             for order, team in rosters(count, middle, reinforce).items()]
    area = tuple(sorted({(x, y) for battle in group for _, _, x, y in battle.slots()}))
    for seat in (1, 2):
        for battle in group:
            yield replace(battle, seat=seat, footprint=area)


def cases(seeds, response="defend", middle=False, reinforce=False):
    for seed in seeds:
        for count in (2, 4, 8):
            for threat in (("long", "charge") if middle else ("bows", "long", "charge")):
                yield from formations(seed, count, threat, response, middle, reinforce)


def measured(panel, entries):
    """Require complete paired deployments. The army under study is the defender."""
    expected = {b.encounter(): b for b in panel}
    sites = {}
    for battle, row in entries:
        spec = expected.pop(battle.encounter(), None)
        if spec is None or spec != battle:
            raise ValueError("unexpected bow deployment")
        threat, count, choice = battle.label.split("-")
        k = battle.seed, threat, count
        if sites.setdefault(k, row["site"]) != row["site"]:
            raise ValueError("the same comparison used different terrain")
        yield dict(seed=battle.seed, response=battle.response, attacker=battle.seat, gap=battle.gap,
                   width=battle.width, facing=battle.facing, site=row["site"], epoch=battle.epoch,
                   threat=threat, count=int(count), choice=choice, attacking=row["attacking"],
                   defending=row["defending"], cost=row["defense"], win=int(row["outcome"] == "lost"),
                   loss=int(row["outcome"] == "clear"), outcome=row["outcome"], lost=row["guards_lost"],
                   lost_value=row["guards_cost"], killed_value=row["own_cost"], exchange=-row["military_net"])
    if expected:
        raise ValueError("incomplete bow comparison")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--seeds", type=int, nargs="+", required=True)
    parser.add_argument("--meeting", action="store_true")
    parser.add_argument("--middle", action="store_true", help="start with Composite Bows and test both upgrades")
    parser.add_argument("--reinforce", action="store_true", help="compare both upgrades with four extra bows")
    parser.add_argument("--report", type=Path, nargs="+", help="verify the specified runs and write a CSV")
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        parser.error("choose distinct seeds")
    panel = list(cases(args.seeds, "classic" if args.meeting else "defend", args.middle or args.reinforce,
                       args.reinforce))
    if args.report:
        import report
        rows = list(measured(panel, report.read(args.report)))
        with args.output.open("x", newline="") as stream:
            writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
        return
    with args.output.open("x") as stream:
        json.dump([c.record() for c in panel], stream, indent=2)
        stream.write("\n")


if __name__ == "__main__":
    main()
