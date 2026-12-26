"""Recreate early attack rosters at the first hit, then vary one tower defense at a time."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scenarios as s
import score

SAMPSON, SPEARMAN, MACE = s.COPPER
ROSTERS = {
    2781: (s.BOW, s.BOW, SAMPSON, SAMPSON, s.BOW, SAMPSON, SAMPSON, s.BOW, SAMPSON, SAMPSON, s.BOW, SAMPSON),
    2782: (s.HORSE, SAMPSON, SAMPSON, MACE, MACE, MACE),
    2784: (s.HORSE, s.HORSE, SPEARMAN, SPEARMAN, SPEARMAN, s.HORSE, s.HORSE, s.HORSE),
}
DEFENSE = {
    "open": (),
    "guard": (SPEARMAN, MACE, s.BOW, s.BOW),
}
DEFENSE["idle"] = DEFENSE["repair"] = DEFENSE["guard"] + ("citizen",)*4


def line(seed, keep):
    if type(keep) is not int or keep < 0:
        raise ValueError("expected a nonnegative Sampson count")
    out = []
    for member in ROSTERS[seed]:
        if member == SAMPSON:
            member = SAMPSON if keep else MACE
            keep -= int(keep > 0)
        out.append(member)
    if keep:
        raise ValueError("too many Sampsons for this formation")
    return tuple(out)


def cases():
    for towers in (1, 2):
        for tower in (*s.EARLY_TOWERS, s.TOWER):
            for post, guard in DEFENSE.items():
                defense = (tower,)*towers + (s.BARRACKS,) + guard
                for original, counts in ((2781, (0, 2, 7)), (2782, (0, 1, 2)), (2784, (0,))):
                    for count in counts:
                        label = f"raid{original}x{count}_{post}"
                        for seed, width, gap in ((2203, 6, 16), (2221, 8, 18)):
                            for seat in (1, 2):
                                yield s.Battle(label, seed, line(original, count), defense,
                                               response="hunt" if guard else "defend", gap=gap, width=width,
                                               seat=seat, repair=post == "repair",
                                               start_epoch=2 if tower in s.EARLY_TOWERS else 3)


def verify(source):
    setup = json.loads((source/"setup.json").read_text())
    actual = [s.Battle.read(row) for row in json.loads((source/"cases.json").read_text())]
    if setup["seconds"] != 195 or actual != list(cases()):
        raise ValueError("expected the original two-sided early attack schedule")
    rows = score.score(source, quiet=True)
    if len(rows) != len(actual):
        raise ValueError("incomplete battle results")
    # With all units unchanged, ordering the citizens to repair must
    # only affect events after the common starting state.
    starts = {}
    for battle, row in zip(actual, rows, strict=True):
        key = battle.seed, battle.epoch, tuple(battle.deployment())
        if starts.setdefault(key, row["initial"]) != row["initial"]:
            raise ValueError("different initial conditions with repair orders")
        yield dict(formation=int(battle.label[4:8]), sampsons=battle.attack.count(SAMPSON),
                   post=battle.label.split("_")[1], tower=battle.defense[0],
                   **{k:row[k] for k in (
                       "seed", "epoch", "seat", "width", "gap", "men", "start", "guards", "towers", "crew",
                       "lost", "guards_lost", "crew_lost", "towers_down", "towers_ms", "rear_kill",
                       "wiped_ms", "repair_orders", "restored_min", "own_cost", "guards_cost",
                       "structures_cost", "military_net", "total_net")})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--report", type=Path, help="rescore the completed schedule instead of generating cases")
    args = parser.parse_args()
    if args.report:
        score.csv_file(args.out, list(verify(args.report)))
    else:
        args.out.write_text(json.dumps([b.record() for b in cases()], indent=2)+"\n")


if __name__ == "__main__":
    main()
