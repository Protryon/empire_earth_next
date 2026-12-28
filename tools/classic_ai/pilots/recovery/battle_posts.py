"""Locate military losses by the last sampled duty in two consecutive ten-minute windows."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import defender_routes as posts
import defense_reach as reach


def station(row):
    duty = row["duty"]
    if duty == "defend":
        return "reserve" if row["role"] == "pool" else "guard"
    if duty in ("attack", "push", "raid"):
        return "offense"
    return duty if duty in ("militia", "retreat") else "other"


def summarize(losses, start, stop, expected):
    """Classify linked, priced deaths. Leave missing or stale observations unassigned."""
    counts = Counter()
    for loss, price in losses:
        if not price or not start <= loss["ms"] < stop or not 16 < int(loss["d"]) <= 25:
            continue
        role = station(loss)
        counts[role] += 1
        counts["linked"] += 1
        counts["attacking"] += loss["goal"] == "attack"
        if role == "reserve":
            counts["reserve_cost"] += price
            counts["reserve_no_hits"] += loss["hits"] == 0
            counts["reserve_new"] += bool(loss["new"]) and loss["ms"] - loss["first_ms"] <= 120000
            counts["reserve_attacking"] += loss["goal"] == "attack"
    if counts["linked"] > expected:
        raise ValueError("too many losses for the paired window")
    fields = ("linked", "attacking", "reserve", "guard", "militia", "offense", "retreat", "other",
              "reserve_cost", "reserve_no_hits", "reserve_new", "reserve_attacking")
    return dict(near=expected, unassigned=expected - counts["linked"], **{k: counts[k] for k in fields})


def windows(root, row, observer, prices):
    seat, start = int(row["seat"]), int(row["at_ms"])
    stop = start + 1200000
    if int(row["end_ms"]) < stop or not row["near_1200"]:
        raise ValueError("incomplete comparison")
    ordinary, watched = [root / row["seed"] / f"{seat}-{name}" for name in (row["policy"], observer)]
    ticks = (watched / "ticks").read_bytes().splitlines()
    match = (ordinary / "ticks").read_bytes().splitlines()
    if not ticks or match[:len(ticks)] != ticks or reach.boundary(ticks, match, stop) is not None:
        raise ValueError(f"observer changed the game in {watched}")
    _, events = posts.observe(posts.game_log.path_lines(watched / "game.log"), seat, stop)
    losses = []
    for loss in events:
        bill = Counter()
        reach.exchange.charge(bill, loss["unit"], prices)
        losses.append((loss, bill["military"]))
    original = list(posts.game_log.path_lines(ordinary / "game.log"))
    for offset in (0, 600):
        lower = start + 1000 * offset
        upper = lower + 600000
        count = int(row["near_600"]) if not offset else int(row["near_1200"]) - int(row["near_600"])
        if reach.positions(original, seat, lower, upper, prices)["near"] != count:
            raise ValueError(f"death count differs from {ordinary}")
        yield dict(seed=row["seed"], seat=seat, policy=row["policy"], observer=observer,
                   at_ms=start, offset_s=offset, **summarize(losses, lower, upper, count))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("pairs", type=Path, help="paired table from defense_reach.py")
    parser.add_argument("output", type=Path)
    parser.add_argument("observers", nargs="+", help="one original=observer mapping per policy")
    args = parser.parse_args()
    mapping = dict(x.split("=", 1) for x in args.observers)
    prices = reach.exchange.prices()
    with args.pairs.open() as data:
        rows = [result for row in csv.DictReader(data) if row["at_ms"]
                for result in windows(args.runs, row, mapping[row["policy"]], prices)]
    if not rows:
        parser.error("no changed games")
    with args.output.open("x", newline="") as stream:
        table = csv.DictWriter(stream, list(rows[0]), lineterminator="\n")
        table.writeheader()
        table.writerows(rows)


if __name__ == "__main__":
    main()
