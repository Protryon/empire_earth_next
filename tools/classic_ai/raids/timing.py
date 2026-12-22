"""Swap P2's observed Copper order times in two full games of seed 51."""
import argparse
import csv
from pathlib import Path
import re
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import copper
import exchange
import pair


ORDER = re.compile(r"EE-AI (\d+) p2 next next.print classic_lua epoch.advance from=1 to=2 ")
CHECK = re.compile(r"trial.timing due=(\d+) force=(\d+) army=(\d+) workers=(\d+) k=(\d+)")
GATE = "    if view.time < due and not (CATCH_UP and M.enemy_ahead(view)) then"
INTERVENTION = """    if view.epoch == 1 and view.time >= START then
        if view.time < START + 1000 then
            print(string.format("trial.timing due=%d force=%d army=%d workers=%d k=%d",due,FORCE,U.military(view,memory,false),U.workers(view,memory),t.personality.standing_army_k))
        end
        if view.time < FORCE then return end
        due = FORCE
    end
"""


def order(folder):
    with (folder / "trace").open(errors="replace") as stream:
        times = [int(m[1]) for line in stream if (m := ORDER.search(line))]
    if len(times) != 1:
        raise ValueError(f"expected one Copper order in {folder}")
    return times[0]


def swap(args, folder, policy, start, force):
    # Replace only the defender's gate. Both seats inherit the same original
    # modules, then the attacker gets its own tested raid variant and civ.lua.
    defender, attacker = folder / "p2tmp", folder / "p3tmp"
    shutil.copytree(args.variants / "incumbent/classic_lua", defender)
    shutil.copytree(args.variants / policy / "classic_lua", attacker)
    source = Path("data/ai/classic_lua/civ.lua")
    shutil.copyfile(source, attacker / source.name)
    script = source.read_text(encoding="utf8")
    if script.count(GATE) != 1:
        raise ValueError("the epoch decision changed")
    change = INTERVENTION.replace("START", str(start)).replace("FORCE", str(force))
    (defender / source.name).write_bytes(script.replace(GATE, change + GATE).encode())
    pair.prepare(folder / "p3", attacker, copper.duel.ENGINES[1], common=defender)
    copper.play(args, 51, folder / "51-p3", folder / "p3", 5400)


def compare(before, after, start, expected):
    with (after / "trace").open(errors="replace") as stream:
        check = next((m for line in stream if (m := CHECK.search(line))), None)
    if not check or int(check[2]) != expected or order(after) != expected:
        raise ValueError(f"intervention failed in {after}")
    a, b = [copper.sim_oracle.tick_lines(folder / "ticks") for folder in (before, after)]
    for folder, ticks in ((before, a), (after, b)):
        if not ticks or copper.sim_oracle.tick_gap(folder / "ticks", ticks):
            raise ValueError(f"incomplete checksum trace in {folder}")
    if len(a) != len(b) or a[-1][1]["ms"] != b[-1][1]["ms"]:
        raise ValueError(f"unequal checksum windows in {after}")
    pre_order = sum(int(entry[1]["ms"]) < start for entry in a)
    matching = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), len(a))
    if not pre_order or matching < pre_order:
        raise ValueError(f"game changed before intervention in {after}")
    return dict(army=int(check[3]), workers=int(check[4]), required_per_1000=int(check[5]),
                pre_order_ticks=pre_order, matching_ticks=matching,
                first_change_ms=int(a[matching][1]["ms"]) if matching < len(a) else None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("original", type=Path, help="uninterrupted control for seed 51")
    parser.add_argument("land", type=Path, help="uninterrupted land-only trial for 51-p3")
    parser.add_argument("--variants", type=Path)
    parser.add_argument("--exe", type=Path)
    parser.add_argument("--data", default="open")
    parser.add_argument("--analyze", action="store_true")
    args = parser.parse_args()
    if not args.analyze and not (args.variants and args.exe):
        parser.error("live runs need --variants and --exe")
    early, late = order(args.original), order(args.land)
    if early >= late:
        parser.error("the original game must order Copper earlier")
    costs, rows = exchange.prices(), []
    for name, policy, before, force in (("early", "land", args.land, early),
                                        ("late", "incumbent", args.original, late)):
        folder = args.root.resolve() / name
        if not args.analyze:
            swap(args, folder, policy, early, force)
        after = folder / "51-p3"
        gate = compare(before, after, early, force)
        for game in (before, after):
            report = copper.read_result(game)
            copper.duel.check_seats(copper.duel.ai_scorecard.start_fields(game / "trace"), copper.ENGINES)
            if (report["setup"]["seed"] != 51 or report["setup"]["game_seconds"] != 5400
                    or report["game_ms"] < 5400000 or report["exit_code"]):
                raise ValueError(f"expected a complete 90-minute seed 51 replay in {game}")
            with (game / "trace").open(errors="replace") as stream:
                sides = exchange.inspect(stream, report["game_ms"], costs)
            own, other = sides[3], sides[2]
            rows.append(dict(seed=51, seat=3, policy=policy, swapped=int(game == after),
                             p2_order_ms=order(game), **gate, income=own["income"], loss=own["loss"],
                             enemy_income=other["income"], enemy_loss=other["loss"], **exchange.balance(own, other)))
    with (args.root / "timing.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, rows[0].keys(), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
