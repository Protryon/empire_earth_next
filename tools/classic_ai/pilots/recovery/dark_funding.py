"""Follow both armies' actual metal spending while Classic is saving for Dark."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_standing as standing
import matched_spending as spending


def interval(lines, seat, end):
    """Return the first request and its actual research receipt, if any."""
    ordered, paid = 0, 0
    for line in lines:
        if "epoch.advance " not in line and "next.cmd research " not in line:
            continue
        ev = spending.worker_orders.EVENT.match(line)
        if not ev or int(ev[2]) != seat or int(ev[1]) > end:
            continue
        at, verb, body = int(ev[1]), ev[4], ev[5]
        if verb == "next.print" and body.startswith("classic_lua epoch.advance from=3 to=4 "):
            ordered = ordered or at
        if verb == "next.cmd" and body.startswith("research "):
            d = spending.game_log.kv(body)
            if d["result"] == "ok" and d["a"] == "4":
                if not ordered or at < ordered or paid:
                    raise ValueError("unexpected Dark Age payment")
                paid = at
    return ordered, paid


def reports(lines, seat, start, last):
    """Use only complete income and spending periods inside the saving interval."""
    income = {}
    for line in lines:
        if " cp income " not in line:
            continue
        rec = spending.worker_orders.EVENT.match(line)
        if not rec or int(rec[2]) != seat:
            continue
        ms = int(rec[1])
        if start <= ms <= last:
            if ms in income:
                raise ValueError("duplicate income period")
            income[ms] = spending.game_log.five(spending.game_log.kv(rec[5])["got"])

    clock, end = spending.spending(lines, seat, last, breakdown=True)
    if list(income) != [ms for ms in clock if ms >= start]:
        raise ValueError("mismatched income and spending periods")
    if len(income) < 2:
        return None
    left, right = next(iter(income)), next(reversed(income))
    _, before = spending.spending(lines, seat, left, breakdown=True)
    totals = dict(start_ms=left, through_ms=right, periods=len(income)-1)
    for i, r in enumerate(spending.RESOURCES):
        if r not in ("gold", "iron", "food"):
            continue
        totals[r] = sum(amounts[i] for ms, amounts in income.items() if ms > left)
        for field in (r, "soldiers_"+r):
            totals["spent_"+field] = end[field] - before[field]
    return totals


def missing_gold(lines, seat, start, end):
    """Use the actual reservation in this game variant. Count discrete samples, not uninterrupted time."""
    goal = first = None
    total = ready = samples = 0
    for line in lines:
        if " next.print classic_lua demand " not in line and " sample epoch=" not in line:
            continue
        fields = line.split(" ", 5)
        if len(fields) < 6 or fields[2] != f"p{seat}":
            continue
        ms = int(fields[1])
        if not start <= ms <= end:
            continue
        d = spending.game_log.kv(line)
        if fields[0] == "EE-AI" and fields[4] == "next.print":
            goal = spending.game_log.five(d["t2"])
            continue
        if fields[0] != "EE-GAME" or fields[3] != "sample" or d["epoch"] != "3" or goal is None:
            continue
        samples += 1
        stock = spending.game_log.five(d["stock"])
        short = [i for i, (have, need) in enumerate(zip(stock, goal, strict=True)) if have < need]
        if short == [3]:
            first = first or ms
            total += 1
            ready += int(d["army"]) >= 24
    return dict(reserve_samples=samples, only_gold=total, first_missing=first, army24=ready)


def record(lines, seat, end, names):
    ordered, paid = interval(lines, seat, end)
    wait = (paid or end) - ordered if ordered else None
    # Never include the payment tick in the interval. The last incomplete
    # report at either end is deliberately excluded from both ledgers.
    detail = reports(lines, seat, ordered, paid-1 if paid else end) if wait else None
    header = dict(seat=seat, end_ms=end, ordered_ms=ordered or None, paid_ms=paid or None, wait_ms=wait)
    if wait:
        header.update(missing_gold(lines, seat, ordered, paid-1 if paid else end))
    if detail is None:
        return header
    buys = Counter(item["name"] for item in standing.purchases(lines, seat, names, maintain_guns=True)
                   if detail["start_ms"] < item["ms"] <= detail["through_ms"] and item["age"] == "3")
    counts = dict(refill_pikes=buys["inf04_phalanx"], refill_riders=buys["cav04_bronze_spear_cavalry"],
                  refill_guns=buys["gun_siege04_catapult"], refill_bows=buys["arch03_simple_bowman"])
    if sum(counts.values()) != buys.total():
        raise ValueError("unexpected Bronze standing unit")
    return header | detail | counts


def collect(prefix, scores, policy, both):
    names = standing.pressure.priority.units()
    seen = set()
    for row in scores:
        if row["policy"] != policy:
            continue
        seed, seat = int(row["seed"]), int(row["seat"])
        if seat not in (1, 2) or row["offset"] != "0" or (seed, seat) in seen:
            raise ValueError("expected a unique unperturbed game per seat")
        seen.add((seed, seat))
        root = Path(f"{prefix}{seat}")/f"rng{policy}00"/str(seed)
        lines = list(spending.game_log.path_lines(root/"game.log"))
        for who in ((seat, 3-seat) if both else (seat,)):
            yield dict(seed=seed, candidate=seat, policy=policy,
                       **record(lines, who, int(row["end_ms"]), names))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("prefix", type=Path, help="duel directory without the trailing seat")
    p.add_argument("scores", type=Path, help="copper_counterfire CSV")
    p.add_argument("--policy", default="home")
    p.add_argument("--both", action="store_true", help="also measure the other player")
    args = p.parse_args()
    with args.scores.open() as f:
        rows = list(collect(args.prefix, csv.DictReader(f), args.policy, args.both))
    if not rows:
        p.error("policy absent from source scores")
    fields = dict.fromkeys(k for r in rows for k in r)
    out = csv.DictWriter(sys.stdout, list(fields), lineterminator="\n")
    out.writeheader()
    out.writerows(rows)


if __name__ == "__main__":
    main()
