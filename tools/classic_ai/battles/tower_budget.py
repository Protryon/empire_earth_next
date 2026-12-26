"""Give a small territory army another 300 resources before it reaches the towers."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scenarios as s
import score

# Surviving soldiers in their original order when the first recall fired.
LONG = "inf06_longsword"
ARCHER = "arch06_cavalry_archer"
ROSTERS = {
    2766: (s.SWORD,)*11,
    2774: (s.BOW,)*3+(s.SWORD,)*4,
    2782: (s.PIKEMAN, s.PIKEMAN, LONG, LONG, LONG, s.PIKEMAN, ARCHER),
    2783: (s.SWORD,)+(s.PIKE,)*3+(s.BOW,)*6,
    2784: (s.HORSE,)*2+(s.COPPER[1],)*3+(s.HORSE,)*3,
    2785: (s.BOW,)+(s.PIKE,)*2+(s.BOW,)*5+(s.PIKE,)*2+(s.BOW,)*3,
    2787: (s.LONGBOW,)*2+(s.PILUM,)*4,
    336257649: (s.HORSE,)*3+(s.BOW, s.HORSE)+(s.BOW,)*7,
}
ARMS = ("none", "swords", "pikes", "ram", "battery")
EXTENDED = ("ram", "battery", "rams", "mixed", "guns", "swordsGun", "pikesGun")


def reinforcements(original):
    if original in (2782, 2787):
        sword, pike, bow, ram, gun, tower = LONG, s.PIKEMAN, s.LONGBOW, "siege06_heavy_ram", s.TREBUCHET, s.TOWERS[1]
    else:
        sword, pike, bow, ram, gun, tower = s.SWORD, s.PIKE, s.BOW, s.RAM, s.GUN, s.TOWER
    return (tower, (sword, pike, bow, bow),
            ((), (sword,)*5, (pike,)*5, (ram, bow, bow), (gun,)))


def cases(extended=False):
    for original, party in ROSTERS.items():
        tower, guard, options = reinforcements(original)
        names = ARMS
        if extended:
            _, swords, pikes, ram, gun = options
            names = EXTENDED
            options = (ram, gun, ram*2, ram+gun, gun*2, swords+gun, pikes+gun)
        for towers in (1, 2):
            for teams in (0, 1, 2):
                defense = (tower,)*towers + (s.BARRACKS,) + guard*teams
                for seed, width, gap in ((2153, 8, 14), (2179, 11, 18)):
                    for seat in (1, 2):
                        group = []
                        for name, extra in zip(names, options, strict=True):
                            if s.cost(extra) != price(name):
                                raise ValueError("wrong reinforcement price")
                            group.append(s.Battle(f"column{original}_{name}", seed, party+extra, defense,
                                                  width=width, gap=gap, seat=seat,
                                                  response="hunt" if teams else "defend"))
                        # Make the ground check include every possible occupied tile, even vacancies.
                        footprint = tuple(sorted({(x, y) for b in group for _, _, x, y in b.slots()}))
                        for battle in group:
                            yield replace(battle, footprint=footprint)


def price(name):
    if name in EXTENDED[2:]:
        return 600
    return 0 if name == "none" else 300


def opening(trace):
    """Compare every timestamped AI record in the first 195 seconds."""
    with trace.open("rb") as lines:
        for line in lines:
            if not line.startswith(b"debugstring EE-AI ") or line.startswith(b"debugstring EE-AI engine "):
                continue
            if int(line.split(maxsplit=3)[2]) >= 195000:
                continue
            # The worker's match number and the schedule token change with the
            # harness. score.score has already validated both against each case.
            line = re.sub(rb"(name|engine)=match[0-9]+\b", rb"\1=match", line)
            yield re.sub(rb"(battle.site .*? token=)[0-9a-f]{16}\b", rb"\1", line)


def compare_horizons(short, long):
    """The extended clock may explain a new kill only if nothing else changed."""
    verified = list(verify(short)), list(verify(long, True))
    for row in range(len(verified[0])//len(ARMS)):
        for arm in ("ram", "battery"):
            a, b = row*len(ARMS)+ARMS.index(arm), row*len(EXTENDED)+EXTENDED.index(arm)
            left, right = verified[0][a], verified[1][b]
            if any(left[k] != right[k] for k in ("formation", "arm", "seed", "seat", "site", "towers", "guards")):
                raise ValueError("different battle at the longer horizon")
            early = list(opening(short / f"{a:05}" / "trace"))
            if not early or early != list(opening(long / f"{b:05}" / "trace")):
                raise ValueError(f"divergence before 195 seconds for {a} and {b}")
    return verified[1]


def verify(source, extended=False):
    setup = json.loads((source/"setup.json").read_text())
    actual = [s.Battle.read(row) for row in json.loads((source/"cases.json").read_text())]
    if setup["seconds"] != (420 if extended else 195) or actual != list(cases(extended)):
        raise ValueError("expected the complete matched reinforcement schedule")
    records = score.score(source, quiet=True)
    names = EXTENDED if extended else ARMS
    for i in range(0, len(actual), len(names)):
        block, data = actual[i:i+len(names)], records[i:i+len(names)]
        if len(data) != len(names) or len({r["site"] for r in data}) != 1:
            raise ValueError("missing or mismatched reinforcement alternatives")
        for arm, battle, result in zip(names, block, data, strict=True):
            original = int(battle.label.split("_")[0].removeprefix("column"))
            budget = result["start"]-s.cost(ROSTERS[original])
            if budget != price(arm):
                raise ValueError("incorrect reinforcement cost")
            yield dict(formation=original, arm=arm, added=budget,
                       **{k: result[k] for k in (
                           "seed", "epoch", "seat", "gap", "width", "site", "guards", "towers",
                           "men", "start", "lost", "guards_lost", "towers_down", "towers_ms",
                           "rear_kill", "wiped_ms", "guns_lost", "tower_to_escort", "gun_to_tower",
                           "own_cost", "guards_cost", "structures_cost", "military_net", "total_net")})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--report", type=Path)
    parser.add_argument("--extended", action="store_true",
                        help="allow seven minutes and compare a second 300-resource purchase")
    parser.add_argument("--compare", type=Path, help="require identical openings to the short battle bank")
    args = parser.parse_args()
    if args.compare:
        if not args.report or not args.extended:
            parser.error("use --compare with --report and --extended")
        score.csv_file(args.out, compare_horizons(args.compare, args.report))
    elif args.report:
        score.csv_file(args.out, list(verify(args.report, args.extended)))
    else:
        args.out.write_text(json.dumps([b.record() for b in cases(args.extended)], indent=2)+"\n")


if __name__ == "__main__":
    main()
