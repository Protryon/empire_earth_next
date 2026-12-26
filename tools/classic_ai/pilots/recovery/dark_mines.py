"""Compare mine assignments and real deliveries before and during the wait for Dark."""
import argparse
from collections import Counter
import csv
from pathlib import Path
from statistics import median
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (0, 2)]
import dark_funding
import supply

spending = dark_funding.spending
METALS = ("gold", "iron")


def measure(lines, seat, start, stop):
    """The open left boundary keeps events on a shared endpoint in one interval."""
    stats = {r: Counter() for r in METALS}
    gaps = {r: [] for r in METALS}
    sites = (s for s in lines if "classic_lua supply.mines " in s)
    for ms, verb, d in supply.records(sites, seat, start+1, stop):
        metal = d["kind"]
        c = stats[metal]
        patches = list(supply.mines([(ms, verb, d)]))
        open_sites = [p for p in patches if p["status"] == "open"]
        c.update(samples=1, assigned=int(d["assigned"]), wanted=int(d["want"]),
                 active=sum(p["workers"] > 0 for p in patches),
                 exposed=sum(p["status"] == "enemy" for p in patches),
                 open_samples=bool(open_sites),
                 vacant_samples=any(p["workers"] == 0 for p in open_sites),
                 room=sum(max(0, p["limit"]-p["workers"]) for p in open_sites),
                 omitted=int(d.get("omitted", 0)))
    last = {}
    for line in lines:
        if " - deposit " not in line and " cp trips " not in line:
            continue
        ev = spending.worker_orders.EVENT.match(line)
        if not ev or int(ev[2]) != seat or not start < int(ev[1]) <= stop:
            continue
        at = int(ev[1])
        d = spending.game_log.kv(ev[5].partition(" | ")[0])
        if ev[4] == "trips":
            for metal in METALS:
                i = spending.RESOURCES.index(metal)
                c = stats[metal]
                for label in ("n", "far", "nodrop"):
                    c[label] += spending.game_log.five(d[label])[i]
            continue
        metal = spending.worker_orders.MINERALS.get(d["res"])
        prev = last.get(d["unit"])
        last[d["unit"]] = (at, metal, d["store"])
        if metal not in METALS:
            continue
        if prev and prev[1:] == (metal, d["store"]):
            if prev[0] > at:
                raise ValueError("deliveries out of order")
            gaps[metal].append(at-prev[0])
        stats[metal].update(loads=1, carried=int(d["carried"]), credited=int(d["amount"]),
                            bonus_loads=float(d["bonus"]) > 0)
    for metal, c in stats.items():
        fields = ("samples assigned wanted active exposed open_samples vacant_samples room omitted "
                  "n far nodrop loads carried credited bonus_loads").split()
        values = gaps[metal]
        yield dict(metal=metal, **{k: c[k] for k in fields},
                   gaps=len(values), median_gap_ms=median(values) if values else None)


def collect(prefix, funding):
    seen = set()
    for r in funding:
        if not r["periods"]:
            continue
        candidate, seed, seat = (int(r[k]) for k in ("candidate", "seed", "seat"))
        tag = r["policy"]
        key = seed, candidate, seat, tag
        if not tag.isascii() or not tag.isalnum() or seat not in (1, 2) or candidate not in (1, 2) or key in seen:
            raise ValueError("invalid or duplicate game")
        seen.add(key)
        path = Path(f"{prefix}{candidate}")/f"rng{tag}00"/str(seed)/"game.log"
        lines = list(spending.game_log.path_lines(path))
        order, paid = dark_funding.interval(lines, seat, int(r["end_ms"]))
        if order != int(r["ordered_ms"]) or paid != int(r["paid_ms"] or 0):
            raise ValueError("saving interval differs from funding report")
        for window, start, stop in (("before", order-600000, order), ("saving", order, int(r["through_ms"]))):
            if not 0 < start < stop <= (paid or int(r["end_ms"])):
                raise ValueError("invalid window")
            for counts in measure(lines, seat, start, stop):
                yield dict(seed=seed, candidate=candidate, seat=seat, policy=tag, paid=int(bool(paid)),
                           window=window, start_ms=start, stop_ms=stop, **counts)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("prefix", type=Path)
    cli.add_argument("funding", type=Path, help="output of dark_funding.py")
    args = cli.parse_args()
    with args.funding.open() as f:
        rows = list(collect(args.prefix, csv.DictReader(f)))
    if not rows:
        cli.error("no complete periods")
    writer = csv.DictWriter(sys.stdout, list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    main()
