"""Separate orders, farm operation, food receipts and reserve at the time of a death."""
import argparse
from bisect import bisect_left
from collections import Counter, defaultdict
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_casualties as victims
import copper_food_losses as food

KEY = ("seed", "seat", "offset", "policy", "comparison", "start_ms", "end_ms")
COUNTS = ("dead", "town", "uncovered", "tower_6", "moving", "fleeing", "militia", "before_contact",
          "job_after_recall", "repeat", "redirect", "reversal", "moving_other", "moving_unknown")


def last_orders(c, orders):
    """Three accepted orders strictly before death, most recent last."""
    recent = [o for o in orders if o["ms"] < c["ms"]][-3:]
    if (recent[-1] if recent else None) != c["before_death"]:
        raise ValueError("different final order")
    return recent


def tally(c, orders):
    moving = c["now"] == "move"
    last = c["before_death"] or {}
    previous = c["before_contact"] or {}
    result = Counter(dead=1, town=0 <= c.get("d", -1) <= 12, uncovered=c["own"] == 0,
                     tower_6=0 <= c["tower"] <= 6, moving=moving)
    recent = last_orders(c, orders)
    if not moving:
        return result
    if not last:
        result["moving_unknown"] += 1
    elif not last.get("withdrawal"):
        result["moving_other"] += 1
        if (len(recent) >= 2 and recent[-2].get("withdrawal") and
                last["action"] in ("gather", "repair", "build") and
                last["ms"] - recent[-2]["ms"] <= victims.worker_orders.REPEAT_MS):
            result["job_after_recall"] += 1
    else:
        result.update(fleeing=1, militia=last["withdrawal"] == "militia",
                      before_contact=bool(previous.get("withdrawal")))
        if len(recent) >= 2 and consecutive(recent[-2], last):
            if tile(recent[-2]) == tile(last):
                result["repeat"] += 1
            else:
                result["redirect"] += 1
                if len(recent) == 3 and consecutive(*recent[:2]) and tile(recent[0]) == tile(last):
                    result["reversal"] += 1
    return result


def tile(order):
    return order["a"], order["b"]


def consecutive(a, b):
    return bool(a.get("withdrawal")) and 0 <= b["ms"]-a["ms"] <= victims.worker_orders.REPEAT_MS


def split(report, samples, price, start, stop):
    """Classify victims by the last prior sample, including ones at the score cutoff."""
    if start >= stop or not samples or samples[-1]["ms"] != stop:
        raise ValueError("invalid time window")
    times = [s["ms"] for s in samples]
    groups = defaultdict(Counter)
    for c in report.get("casualties", ()):
        if not start <= c["ms"] <= stop:
            continue
        index = bisect_left(times, c["ms"])-1
        if index < 0:
            raise ValueError("death without a preceding sample")
        s = samples[index]
        key = (s["age"] >= 2, s["staffed"] >= 8, s["food_5"] >= 15 * price, s["stock"] >= 5 * price)
        groups[key].update(tally(c, report["histories"][c["worker"]]["orders"]))
    return groups


def compare(bank, table, second=None):
    seen = set()
    for row in victims.panel.stats.read([table]):
        key = {k: row[k] for k in KEY}
        label = tuple(key.values())
        if label in seen:
            raise ValueError("duplicate game and policy")
        seen.add(label)
        start, stop, seat = (int(row[k]) for k in ("start_ms", "end_ms", "seat"))
        root = second if second is not None and seat == 2 else bank
        folder = root/f"rng{row['policy']}{int(row['offset']):02d}"/row["seed"]
        lines = list(food.LOG.path_lines(folder/"game.log"))
        price = food.purchases.citizen_price(lines, seat, stop)
        samples, _ = food.ledger(lines, seat, stop)
        deaths = list(victims.deaths(lines, seat, stop))
        report = victims.worker_orders.order_summary(lines, seat, per_death=True, include_evacuations=True,
                                                      history_for={int(d[1]) for d in deaths})
        traced = [(c["ms"], str(c["worker"])) for c in report.get("casualties", ()) if c["ms"] <= stop]
        if traced != [d[:2] for d in deaths]:
            raise ValueError(f"victims differ on {folder}")
        if any(e["ms"] <= stop and e.get("result") == "ok" and not e.get("identified")
               for e in report["evacuations"]):
            raise ValueError(f"unknown evacuation roster on {folder}")
        groups = split(report, samples, price, start, stop)
        for item in ("dead", "moving", "town", "uncovered", "tower_6"):
            if sum(c[item] for c in groups.values()) != int(row["early_"+item])+int(row["later_"+item]):
                raise ValueError(f"mismatched {item} on {folder}")
        for state, counts in sorted(groups.items()):
            yield key | dict(zip(("copper", "plots", "flow", "cash"), map(int, state), strict=True)) | {
                name: int(counts[name]) for name in COUNTS}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--second", type=Path)
    args = parser.parse_args()
    victims.panel.write(args.folder/"escapes.csv", list(compare(args.bank, args.folder/"losses.csv", args.second)),
                        [*KEY, "copper", "plots", "flow", "cash", *COUNTS])
