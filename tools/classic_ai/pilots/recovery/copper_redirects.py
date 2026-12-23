"""Check whether repeated retreat destinations hide changes in orders on the same games."""
from collections import Counter
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_temple as temple
import copper_panel as panel
import worker_orders

LOG = panel.audit.LOG
KEYS = ("seed", "seat", "offset", "policy", "sample_ms")


def classify(chain):
    """The chain ends when a worker takes another job or two withdrawals are over 12 seconds apart."""
    if len(chain) < 2:
        return None
    if chain[-2] == chain[-1]:
        return "repeated"
    if len(chain) >= 3 and chain[-3] == chain[-1]:
        return "turnback"
    return "other_change"


def history(orders):
    """Track consecutive commands and consecutive distinct targets on the same time line."""
    raw, distinct = [], []
    previous = None
    for order in orders:
        ms = order["ms"]
        if previous is not None and ms < previous:
            raise ValueError("worker orders out of sequence")
        if not order.get("withdrawal") or previous is None or ms-previous > worker_orders.REPEAT_MS:
            raw.clear()
            distinct.clear()
        previous = ms
        if order.get("withdrawal"):
            goal = order["a"], order["b"]
            raw.append(goal)
            if not distinct or distinct[-1] != goal:
                distinct.append(goal)
        yield order, classify(raw), classify(distinct)


def report(lines, seat, end):
    wanted = set()
    for line in lines:
        if f" p{seat} next next." not in line:
            continue
        if " next.members move " in line:
            wanted.update(map(int, LOG.kv(line)["units"].split(",")))
        elif " next.cmd move n=1 " in line:
            wanted.add(int(LOG.kv(line)["first"]))
        elif " next.death " in line:
            wanted.add(int(LOG.kv(line)["id"]))
    trace = worker_orders.order_summary(lines, seat, per_death=True, include_evacuations=True, history_for=wanted)
    for row in trace["evacuations"]:
        if row["ms"] <= end and row["result"] == "ok":
            if not row["identified"] or not set(row["workers"]) <= wanted:
                raise ValueError("unknown withdrawal roster")
    return trace


def count(trace, start, end):
    """Count accepted militia orders once. At death, a repeated order can still point back to the same turn."""
    totals = Counter()
    turns = set()
    histories = {}
    for worker, data in trace["histories"].items():
        events = histories[worker] = list(history(data["orders"]))
        for order, raw, distinct in events:
            if order.get("withdrawal") != "militia" or not start <= order["ms"] <= end:
                continue
            totals["selections"] += 1
            totals["repeated"] += raw == "repeated"
            totals["turnbacks"] += raw == "turnback"
            if raw in ("other_change", "turnback"):
                totals["redirected"] += 1
                if distinct == "turnback":
                    totals["distinct_turns"] += 1
                    turns.add(worker)
    for item in trace["casualties"]:
        if not start <= item["ms"] <= end or item["now"] != "move":
            continue
        last = item["before_death"] or {}
        if last.get("withdrawal") != "militia":
            continue
        recent = next((event for event in reversed(histories[item["worker"]])
                       if event[0]["ms"] < item["ms"]), None)
        if not recent or recent[0] != last:
            raise ValueError("final order is inconsistent")
        _, raw, distinct = recent
        totals["moving"] += 1
        totals["dead_after_repeat"] += raw == "repeated"
        totals["dead_after_turn"] += raw == "turnback"
        totals["dead_after_distinct_turn"] += distinct == "turnback"
        totals["dead_after_distinct_change"] += distinct in ("turnback", "other_change")
    totals["workers_turning"] = len(turns)
    fields = ("selections", "repeated", "redirected", "turnbacks", "distinct_turns", "workers_turning",
              "moving", "dead_after_repeat", "dead_after_turn", "dead_after_distinct_turn", "dead_after_distinct_change")
    return {k: totals[k] for k in fields}


def audit(root, folder, change):
    def key(r):
        return tuple(r[k] for k in ("seed", "seat", "offset", "sample_ms"))
    starts = {}
    for row in panel.stats.read([folder/"workers.csv"]):
        if row["policy"] == change:
            if key(row) in starts:
                raise ValueError("duplicate first change")
            starts[key(row)] = row
    seen = set()
    for r in panel.stats.read([folder/"games.csv"]):
        if r["policy"] not in ("home", change):
            continue
        label = key(r), r["policy"]
        if label in seen:
            raise ValueError("duplicate game")
        seen.add(label)
        path = root / ("rng"+r["policy"]+f'{int(r["offset"]):02d}') / r["seed"] / "game.log"
        seat, end = int(r["seat"]), int(r["sample_ms"])
        lines = list(LOG.path_lines(path))
        paid, _ = temple.account(lines, seat, end)
        if r["bronze_ms"] and (not paid or paid > int(r["bronze_ms"])):
            raise ValueError("missing payment")
        result = {k: r[k] for k in KEYS} | dict(bronze_paid_ms=paid)
        if key(r) in starts:
            old = starts[key(r)]
            start = int(old["first_ms"])
            trace = report(lines, seat, end)
            stats = count(trace, start, end)
            prefix = "before_" if r["policy"] == "home" else "after_"
            for k in ("selections", "repeated", "redirected", "turnbacks"):
                if int(old[prefix+k]) != stats[k]:
                    raise ValueError(f"different {k} on {path}")
            early = count(trace, start, min(end, start+600_000-1))
            result.update(first_ms=start, **stats, **{"early_"+k: v for k, v in early.items()})
        yield result
    if any((k, name) not in seen for k in starts for name in ("home", change)):
        raise ValueError("missing game for a changed pair")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("folder", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--change", default="remember")
    args = p.parse_args()
    panel.write(args.output, list(audit(args.root, args.folder, args.change)))
