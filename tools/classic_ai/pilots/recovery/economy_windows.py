"""Attribute changes in collection to work time, jobs and deliveries in full games or continuations."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (0, 2, 3)]
import game_log
import local_bank
import local_duel
import supply
import worker_orders

RES = supply.RESOURCES
FARMS = ("b_farm", "b_robotic_farm")


def activity(samples, start, end, key):
    """Use the same trapezoidal integral as local_duel, over real interval lengths."""
    ticks = 0
    for i in range(start, end):
        a, b = samples[i], samples[i + 1]
        ticks += (a[key] + b[key]) * (b["ms"] - a["ms"])
    return round(ticks / 120000, 3)


def deliveries(lines, seat, start, end):
    """Measure actual unloaded resources on the same clock as losses, excluding refunds."""
    traced = False
    paid = [0] * len(RES)
    for line in lines:
        if " deposit " not in line:
            continue
        event = worker_orders.EVENT.match(line)
        if not event or event[4] != "deposit":
            continue
        traced = True
        if int(event[2]) == seat and start <= int(event[1]) < end:
            data = game_log.kv(event[5])
            index, amount = int(data["res"]) - 2, int(data["amount"])
            if not 0 <= index < len(paid) or amount < 0:
                raise ValueError("invalid deposit")
            paid[index] += amount
    if not traced:
        return dict.fromkeys(("delivered", *RES))
    return dict(delivered=sum(paid), **dict(zip(RES, paid, strict=True)))


def events(lines, seat, boats):
    for line in lines:
        if (m := worker_orders.EVENT.match(line)) and int(m[2]) == seat:
            ms, verb = int(m[1]), m[4]
            if verb == "deposit":
                d = game_log.kv(m[5])
                resource = int(d["res"]) - 2
                if resource not in range(len(RES)):
                    raise ValueError(f"unexpected resource at {ms}")
                name = "fish" if not resource and d["cls"] in boats else RES[resource]
                yield ms, "delivered_" + name, int(d["amount"])
            elif verb == "building.lost":
                d = game_log.kv(m[5])
                if d["unit"] in FARMS:
                    yield ms, "lost_built_farms" if int(d["built"]) else "lost_unfinished_farms", 1
            elif verb == "next.death" and m[5].startswith("unit=boat "):
                yield ms, "boat_deaths", 1


def summarize(samples, plots, receipts, start, end):
    if start < 0 or end <= start or start % 30 or end % 30:
        raise ValueError("select two increasing 30-second sample times")
    a, b = start // 30, end // 30
    if a not in samples:
        raise ValueError(f"no starting sample at {start}s")
    if b not in samples:
        raise ValueError(f"game ended before {end}s")
    first, last = samples[a], samples[b]
    row = dict(start_s=start, end_s=end, start_ms=first["ms"], end_ms=last["ms"])
    for k in ("gathered", *RES, "lost_citizens", "lost_army", "lost_buildings"):
        row[k] = last[k] - first[k]
    for k in ("workers", "boats", "working", "idle", "army", "strength", "epoch"):
        row[k] = last[k]
    for k in RES:
        row["stock_" + k] = last["stock_" + k]
        row["gather_" + k] = last["gather_" + k]
        row[k + "_minutes"] = activity(samples, a, b, "gather_" + k)
    row["working_minutes"] = activity(samples, a, b, "working")
    for k in ("granaries", "built", "staffed", "unfinished"):
        row[k] = plots.get(last["ms"], {}).get(k)
    counted = Counter()
    for ms, key, amount in receipts:
        if first["ms"] < ms <= last["ms"]:
            counted[key] += amount
    for key in ("boat_deaths", "lost_built_farms", "lost_unfinished_farms"):
        row[key] = counted[key]
    names = ["delivered_" + k for k in (*RES, "fish")]
    traced = any(key in names for _, key, _ in receipts)
    for key in names:
        row[key] = counted[key] if traced else None
    row["delivered"] = sum(counted[k] for k in names) if traced else None
    return row


def windows(log, seat, intervals, *, resumed=False):
    _, _, sides, _ = local_duel.read(log, resumed=resumed)
    plots = {ms: data for ms, key, data in supply.records(game_log.path_lines(log), seat) if key == "fields"}
    loads = list(events(game_log.path_lines(log), seat, local_bank.fishing_classes()))
    for start, end in intervals:
        yield summarize(sides[seat], plots, loads, start, end)


def paired_windows(pairs, intervals):
    """Compare the same seat, clock and full observation period within each pair."""
    for (a, old), (b, new) in pairs:
        seat, end = int(a["seat"]), int(a["last_sample_ms"])
        before = windows(old, seat, intervals)
        after = windows(new, seat, intervals)
        for x, y in zip(before, after, strict=True):
            if x["start_ms"] != y["start_ms"] or x["end_ms"] != y["end_ms"] or x["end_ms"] > end:
                raise ValueError(f"unmatched observation period on seed {a['seed']} seat {seat}")
            for score, row in ((a, x), (b, y)):
                yield dict(seed=score["seed"], seat=seat, policy=score["policy"], **row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--game", action="append", nargs=2, metavar=("LABEL", "LOG"))
    source.add_argument("--scores", nargs=3, type=Path, action="append", metavar=("CSV", "CONTROL", "TRIAL"))
    parser.add_argument("--seat", type=int, choices=(1, 2))
    parser.add_argument("--resumed", action="store_true", help="use the original game clock after a reload")
    parser.add_argument("--window", required=True, action="append", type=int, nargs=2, metavar=("FROM_S", "TO_S"))
    args = parser.parse_args()
    if args.scores:
        if args.seat or args.resumed:
            parser.error("--scores reads the seat and clock from each full-game comparison")
        import granary_pairs
        rows = list(paired_windows(granary_pairs.score_pairs(args.scores), args.window))
    else:
        if not args.seat:
            parser.error("--game requires --seat")
        rows = [dict(policy=label, seat=args.seat, **row) for label, path in args.game
                for row in windows(Path(path), args.seat, args.window, resumed=args.resumed)]
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
