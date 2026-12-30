"""Find the busiest ten seconds of paid training per Classic building and epoch."""

import argparse
from collections import Counter, defaultdict, deque
import csv
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import game_log

TREE = Path(__file__).resolve().parents[2] / "data/db/dbtechtree.csv"
EVENT = re.compile(r"EE-(?:GAME|AI) (\d+) p(\d+) (?:(?:sample epoch|epoch to)=(\d+)\b|next next.cmd train )")
FIELDS = ("player", "epoch", "first", "producer", "start_ms", "last_ms", "orders",
          "units", "total_units", "listed_food", "listed_wood", "listed_stone",
          "listed_gold", "listed_iron", "listed_work_ms", "food_left", "gold_left", "composition")
WINDOW = 10_000


def catalog(tree=TREE):
    with tree.open() as stream:
        rows = csv.DictReader(line for line in stream if not line.startswith("#"))
        return {int(r["mID"]): r for r in rows if r["mMakesUnit"] == "1"}


def _peak(orders):
    # Keep the first tied window. Count admitted units (n), even if the
    # player requested a larger batch (b). Endpoints ten seconds apart
    # cannot share a window.
    window = deque()
    units = most = 0
    for command in orders:
        while window and command[0] - window[0][0] >= WINDOW:
            units -= window.popleft()[1]
        units += command[1]
        window.append(command)
        if units > most:
            most, best = units, list(window)
    return best, most


def bursts(lines, units, *, player=None, through_ms=None):
    epochs = {}
    groups = defaultdict(list)
    for line in lines:
        hit = EVENT.match(line)
        if not hit:
            continue
        ms, seat = map(int, hit.groups()[:2])
        if (player is not None and player != seat) or (through_ms is not None and ms > through_ms):
            continue
        if hit[3] is not None:
            epochs[seat] = int(hit[3])
            continue
        q = dict(item.split("=", 1) for item in line[hit.end():].split() if "=" in item)
        if q.get("result") != "ok" or "first" not in q:
            continue
        site = int(q["first"])
        # A multi-building selection doesn't tell us which queue grew.
        if q.get("ids") != game_log.selection_hash([site]):
            continue
        n = int(q["n"])
        if n <= 0:
            raise ValueError(f"empty successful queue receipt at {ms}")
        tech = int(q["a"])
        if tech not in units:
            raise ValueError(f"no training data for tech {tech} at {ms}")
        key = seat, epochs.get(seat), site
        group = groups[key]
        if group and group[-1][0] > ms:
            raise ValueError("training log must contain one match in chronological order")
        group.append((ms, n, units[tech], q))
    for (seat, epoch, site), orders in groups.items():
        best, count = _peak(orders)
        names = Counter()
        for _, n, unit, _ in best:
            names[unit["mUnitClass"]] += n

        def cost(field):
            return sum(int(row[field]) * n for _, n, row, _ in best)

        stock = best[-1][3]
        yield dict(player=seat, epoch=epoch, first=site,
                   producer="/".join(sorted({row["parents[0]"] for _, _, row, _ in best})),
                   start_ms=best[0][0], last_ms=best[-1][0], orders=len(best),
                   units=count, total_units=sum(o[1] for o in orders),
                   listed_food=cost("mCost2"), listed_wood=cost("mCost3"),
                   listed_stone=cost("mCost4"), listed_gold=cost("mCost5"),
                   listed_iron=cost("mCost6"), listed_work_ms=cost("mBuildTime"),
                   food_left=stock.get("f"), gold_left=stock.get("g"),
                   composition="/".join(f"{n}*{name}" for name, n in names.items()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--tree", type=Path, default=TREE)
    parser.add_argument("--player", type=int)
    parser.add_argument("--through-ms", type=int)
    args = parser.parse_args()
    out = csv.DictWriter(sys.stdout, fieldnames=FIELDS)
    out.writeheader()
    try:
        out.writerows(bursts(game_log.path_lines(args.log), catalog(args.tree),
                             player=args.player, through_ms=args.through_ms))
    except ValueError as err:
        parser.error(str(err))


if __name__ == "__main__":
    main()
