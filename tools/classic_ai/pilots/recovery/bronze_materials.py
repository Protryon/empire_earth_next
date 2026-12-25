"""Trace the wood reservation for a Bronze prerequisite from a verified pair of games."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import playtest_economy as economy
import priority

panel = economy.cf.panel
MINUTE = economy.MINUTE


def university_id(db=priority.exchange.TREE.with_name("dbobjects.csv")):
    with db.open() as f:
        rows = csv.DictReader(line for line in f if not line.startswith("#"))
        uid, = (r["row"] for r in rows if r["id"] == "b_university")
    return uid


def history(lines, seat, end, university, classes):
    """Count only payments between the reservation and the Bronze request, stopping at the shared sample."""
    start = built = requested = first = first_bow = None
    spent = Counter()
    high_wood = high_stone = None
    for line in lines:
        if f" p{seat} " not in line or " | " not in line:
            continue
        event = economy.orders.EVENT.match(line)
        if not event or int(event[1]) > end:
            continue
        ms, verb = int(event[1]), event[4]
        body, _, stock = event[5].partition(" | ")
        if verb == "next.print" and body == "classic_lua bronze.university":
            if start is not None:
                raise ValueError("duplicate reservation")
            start = ms
        if verb == "next.print" and body.startswith("classic_lua epoch.advance from=2 to=3 "):
            requested = ms
            break
        if start is None:
            continue
        cash = economy.log.kv(stock)
        wood, stone = int(cash["w"]), int(cash["s"])
        if wood < 0 or stone < 0:
            raise ValueError("invalid stock")
        if ms < start+3*MINUTE:
            high_wood = max(high_wood or 0, wood)
            high_stone = max(high_stone or 0, stone)
        if first is None and wood >= 175 and stone >= 50:
            first = ms
        if verb != "next.cmd":
            continue
        d = economy.log.kv(body)
        if d["result"] != "ok":
            continue
        if body.startswith("build ") and d["a"] == university and built is None:
            built = ms
        if body.startswith("train "):
            name = classes[d["a"]]
            n = int(d["n"])
            if n < 1:
                raise ValueError("no unit in accepted order")
            spent[name] += n
            if name == "arch03_simple_bowman" and first_bow is None:
                first_bow = ms
    if requested is not None and start is not None and requested < start:
        raise ValueError("nonchronological attempt")
    delay = built-start if built is not None else None
    return dict(reserve_ms=start, early_max_wood=high_wood, early_max_stone=high_stone,
                first_full_list_price_ms=first, first_bow_ms=first_bow, university_ms=built,
                delay_ms=delay, requested_ms=requested, bowmen=spent["arch03_simple_bowman"] if start else None)


def compare(roots, games):
    university, classes = university_id(), priority.units()
    seen = set()
    for a, b in zip(games[::2], games[1::2], strict=True):
        key = tuple(int(a[k]) for k in ("seed", "seat", "offset"))
        if (key in seen or key[1] not in (1, 2) or a["policy"] != "home" or b["policy"] == a["policy"]
                or a["order_ms"] or any(a[k] != b[k] for k in ("seed", "seat", "offset", "sample_ms"))):
            raise ValueError("unmatched openings")
        seen.add(key)
        start = None
        for row in (a, b):
            path = panel.folder_for(roots[0], row, roots[1])/"game.log"
            detail = history(economy.log.path_lines(path), key[1], int(row["sample_ms"]), university, classes)
            if row is a:
                start = detail["reserve_ms"]
            elif start != detail["reserve_ms"] or (b["order_ms"] and (
                    start is None or int(b["order_ms"]) < start)):
                raise ValueError("change before requesting materials")
            keys = ("seed", "seat", "offset", "policy", "sample_ms", "copper_ms", "bronze_ms", "result")
            yield dict(trial=b["policy"], order_ms=b["order_ms"]) | {k:row[k] for k in keys} | detail


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("roots", type=Path, nargs=2)
    parser.add_argument("out", type=Path)
    parser.add_argument("panels", type=Path, nargs="+")
    args = parser.parse_args()
    records = []
    for path in args.panels:
        with path.open() as f:
            records.extend(compare(args.roots, list(csv.DictReader(f))))
    panel.write(args.out, records)
    print(len(records)//2, "paired Bronze checks")


if __name__ == "__main__":
    main()
