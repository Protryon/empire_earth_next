"""Count accepted and refused Classic orders by technology on verified Copper seats."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import exchange
import hospital

ORDER = re.compile(r"next next.cmd (research|garrison) n=\d+ a=(-?\d+) .*?result=(\w+) reason=(\w+)")
IMPROVE = re.compile(r"next next.print classic_lua army.improve bought=(\d+)")


def read_tree(path=exchange.TREE):
    with path.open() as f:
        return {int(r["mID"]): (r["id"], r["mKind"])
                for r in csv.DictReader(line for line in f if not line.startswith("#"))}


def order_event(msg, tree):
    if bought := IMPROVE.match(msg):
        return "improve", "unit_attributes", "ok", "none", int(bought[1])
    if order := ORDER.match(msg):
        kind, value, result, reason = order.groups()
        name = "garrison_order"
        if kind == "research":
            tech = int(value)
            if 0 <= tech < 15:
                kind, name = "epoch", f"epoch_{tech}"
            else:
                name, code = tree[tech]
                if code == "9":
                    kind = "storage"
        return kind, name, result, reason, 1


def inspect(lines, tree):
    counts = Counter()
    for line in lines:
        if "next.cmd research " not in line and "next.cmd garrison " not in line and "army.improve bought=" not in line:
            continue
        event = hospital.EVENT.match(line)
        if event and (order := order_event(event[3], tree)):
            kind, name, result, reason, n = order
            counts[int(event[2]), kind, name, result, reason] += n
    return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("verified", type=Path)
    parser.add_argument("--tree", type=Path, default=exchange.TREE)
    args = parser.parse_args()
    tree = read_tree(args.tree)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["seed", "seat", "kind", "item", "result", "reason", "count"])
    for game in json.loads((args.verified / "results.json").read_text()):
        if game["candidate"] is not None or not game["verified_ticks"]:
            parser.error("expected verified controls")
        with (args.verified / str(game["seed"]) / "trace").open(errors="replace") as f:
            counts = inspect(f, tree)
        for key, count in sorted(counts.items()):
            writer.writerow([game["seed"], *key, count])


if __name__ == "__main__":
    main()
