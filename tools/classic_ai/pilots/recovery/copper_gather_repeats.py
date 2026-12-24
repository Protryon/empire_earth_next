"""Count accepted stops followed immediately by the same gathering order in Classic games."""
import argparse
from bisect import bisect_right
from collections import Counter, defaultdict
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_returners as returns

orders = returns.orders
panel = returns.panel
log = returns.food.LOG


def sequences(history, deposits, begin, end):
    """Require consecutive successful commands. Another worker can act between them."""
    result = Counter()
    previous = None
    for j, order in enumerate(history):
        at = order["ms"]
        if order["action"] != "stop" or not begin <= at <= end or not j:
            continue
        before = history[j-1]
        if before["action"] != "gather":
            continue
        result["released"] += 1
        if j+1 == len(history):
            continue
        after = history[j+1]
        if after["ms"] != at or after["action"] != "gather":
            continue
        result["assigned"] += 1
        if before["a"] != after["a"]:
            continue
        result["same"] += 1
        result["single"] += (order["n"] == 1)
        if bisect_right(deposits, at) == bisect_right(deposits, before["ms"]):
            result["no_load"] += 1
        if at - before["ms"] <= 12_000:
            result["quick"] += 1
            if previous == j-2:
                result["again"] += 1
        previous = j
    result["affected"] = int(result["same"] > 0)
    result["at_least_ten"] = int(result["same"] >= 10)
    return result


def summary(lines, seat, begin, end):
    workers = set()
    deposits = defaultdict(list)
    for line in lines:
        if " next.cmd gather " not in line and " - deposit " not in line:
            continue
        event = orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > end:
            continue
        data = log.kv(line)
        if event[4] == "deposit" and int(data["amount"]) > 0:
            deposits[int(data["unit"])].append(int(event[1]))
        if event[4] == "next.cmd" and data["result"] == "ok" and data["n"] == "1":
            workers.add(int(data["first"]))
    info = orders.order_summary(lines, seat, history_for=workers)
    counts = Counter()
    for uid, history in info["histories"].items():
        counts.update(sequences(history["orders"], deposits[uid], begin, end))
    return {k: counts[k] for k in ("released", "assigned", "same", "single", "no_load", "quick", "again",
                                   "affected", "at_least_ten")}


def report(bank, table, second=None):
    for row in panel.stats.read([table]):
        end = int(row["sample_ms"])
        begin = int(row["roll_ms"]) if row["roll_ms"] else end+1
        path = panel.folder_for(bank, row, second)/"game.log"
        counts = summary(list(log.path_lines(path)), int(row["seat"]), begin, end)
        yield {k: row[k] for k in returns.KEY} | counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--second", type=Path)
    args = parser.parse_args()
    panel.write(args.folder/"repeats.csv", list(report(args.bank, args.folder/"games.csv", args.second)))
