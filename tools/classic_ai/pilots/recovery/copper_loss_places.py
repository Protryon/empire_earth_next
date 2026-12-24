"""Locate worker losses by time, farm income and nearby defense, with time at risk."""
import argparse
from bisect import bisect_left
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_casualties as victims
import copper_food_losses as food
import copper_panel as panel

KEY = ("seed", "seat", "offset", "policy")
MEASURES = ("citizen_ms", "dead", "town", "edge", "far", "unknown", "mining", "moving", "uncovered",
            "tower_6", "uncovered_tower", "uncovered_town", "uncovered_moving", "uncovered_no_tower")


def split(samples, deaths, start, stop):
    """The last sample strictly before death defines the income class. Include ties at the final clock."""
    if not samples or samples[-1]["ms"] != stop or start >= stop:
        raise ValueError("bad decision or cutoff")
    times = [r["ms"] for r in samples]
    cut = min(start+600_000, stop)
    counts = {(phase, rich): Counter() for phase in ("early", "later") for rich in (False, True)}
    for a, b in zip(samples, samples[1:]):
        lo, hi = a["ms"], b["ms"]
        if hi <= lo or hi-lo > 31_000:
            raise ValueError("incomplete sampling")
        for section, begin, end in (("early", start, cut), ("later", cut, stop)):
            overlap = max(0, min(hi, end)-max(lo, begin))
            counts[section, a["rich"]]["citizen_ms"] += a["workers"]*overlap
    for t, _, band, defenders, tower, job, action, _ in deaths:
        if t < start:
            continue
        i = bisect_left(times, t)-1
        if i < 0 or t > stop:
            raise ValueError("unmatched death")
        c = counts["early" if t < cut else "later", samples[i]["rich"]]
        where = ("town", "edge", "far", "unknown")[food.LOG.DISTANCE_BANDS.index(band)]
        moving, close = action == "move", 0 <= tower <= 6
        c[where] += 1
        c.update(dead=1, mining=job in ("iron", "gold"), moving=moving, tower_6=close)
        if defenders == 0:
            c.update(uncovered=1, uncovered_tower=close, uncovered_town=where == "town",
                     uncovered_moving=moving, uncovered_no_tower=tower < 0)
    return counts


def classify(root, path, second=None):
    for row in panel.stats.read([path]):
        key = {k: row[k] for k in KEY}
        end, start, seat = (int(row[k]) for k in ("end_ms", "start_ms", "seat"))
        folder = panel.folder_for(root, row, second)
        lines = list(food.LOG.path_lines(folder/"game.log"))
        price = food.purchases.citizen_price(lines, seat, end)
        samples, _ = food.ledger(lines, seat, end)
        food.supply(samples, price)
        deaths = list(victims.deaths(lines, seat, end))
        counts = split(samples, deaths, start, end)
        for phase in ("early", "later"):
            total = counts[phase, False]+counts[phase, True]
            for item in ("dead", "town", "edge", "far", "mining", "uncovered", "moving", "tower_6"):
                if total[item] != int(row[phase+"_"+item]):
                    raise ValueError(f"{phase} {item} disagrees in {folder}")
        for (phase, rich), c in counts.items():
            yield key | dict(trial=row["comparison"], sample_ms=end, start_ms=start, phase=phase, rich=int(rich),
                             **{k: int(c[k]) for k in MEASURES})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--second", type=Path, help="separate game directory for seat two")
    args = parser.parse_args()
    panel.write(args.folder/"places.csv", list(classify(args.root, args.folder/"losses.csv", args.second)))
