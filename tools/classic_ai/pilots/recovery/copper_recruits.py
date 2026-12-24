"""Audit train orders that use the projected wait for the next age, on the shared clock."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fleet as fleet
import copper_orders as orders
import copper_panel as panel
import copper_resupply as supply

PREFIX = "next next.print classic_lua army.replace "


def catalog(path):
    with path.open() as f:
        rows = csv.DictReader(line for line in f if not line.startswith("#"))
        return {int(r["mID"]): r["mUnitClass"] for r in rows if r["mMakesUnit"] == "1"}


def citizen_price(lines, seat, end):
    """Observe one-citizen debits between consecutive same-player snapshots on the same step."""
    prices = set()
    previous = None
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} " not in line:
            continue
        _, ms, player, body = line.split(" ", 3)
        if player != f"p{seat}" or not 30_000 <= int(ms) <= end:
            continue
        match = orders.STOCK.search(body)
        if not match:
            previous = None
            continue
        stock = tuple(map(int, match.groups()))
        if previous and ms == previous[0] and previous[1][1:] == stock[1:]:
            command = orders.TRAIN.match(body)
            if command and command.groups() == ("1", "1074", "1", "ok", "none"):
                prices.add(previous[1][0]-stock[0])
        previous = ms, stock
    if len(prices) != 1 or min(prices) <= 0:
        raise ValueError(f"missing or conflicting citizen food prices for player {seat}: {sorted(prices)}")
    return prices.pop()


def inspect_order(command, message, classes, measured, *, limit=None, food=50):
    train = orders.TRAIN.match(command)
    paid = orders.STOCK.search(command)
    printed = orders.STOCK.search(message)
    if (not train or train[1] != "1" or train.groups()[2:] != ("1", "ok", "none")
            or not paid or not printed or paid.groups() != printed.groups()):
        raise ValueError("expected a single paid training order followed by the receipt")
    data = panel.audit.LOG.kv(message.partition(" | ")[0])
    tech = int(train[2])
    if classes.get(tech) != data["class"] or not 3 <= int(data["age"]) <= 5 or int(data["army"]) < 0:
        raise ValueError("unexpected tech or era for this order")
    values = {k: supply.force_supply.amounts(data[k]) for k in ("stock", "cost", "goal", "rate")}
    stock, cost, goal, rate = (values[k] for k in ("stock", "cost", "goal", "rate"))
    def permitted(before):
        if before[0] - cost[0] < 2*food or not supply.spare(dict(values, stock=before, share=1000), cost):
            return False
        return not measured or all(x - c >= g or 2*c <= r
                                   for x, c, g, r in zip(before, cost, goal, rate, strict=True))
    if not permitted(stock):
        raise ValueError("purchase outside income rule")
    # The view is taken before the other orders on this update. The command shows
    # what was left after this order. Also check the forecast with earlier spending.
    after = tuple(map(int, paid.groups()))
    before = tuple(x + c for x, c in zip(after, cost, strict=True))
    guard = {}
    if limit is not None:
        if limit not in ("eight", "pressure") or not {"threat", "strength"} <= data.keys():
            raise ValueError("missing reinforcement condition")
        guard = dict(threat=int(data["threat"]), strength=int(data["strength"]), citizen_food=food)
        if limit == "eight" and int(data["army"]) >= 8:
            raise ValueError("buy above the defender limit")
        if limit == "pressure" and guard["threat"] <= guard["strength"]:
            raise ValueError("buy without a stronger enemy")
    return dict(age=int(data["age"]), army=int(data["army"]), unit=data["class"], tech=tech, **guard,
                **{k: data[k] for k in values}, wait=str(supply.time_left(goal, stock, rate)),
                after="/".join(map(str, after)), changed_stock=int(stock != before),
                permitted_at_purchase=int(permitted(before)))


def payments(lines, seat, end, classes, measured, *, limit=None, food=50):
    previous, last = None, -1
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} " not in line:
            continue
        _, ms, player, body = line.split(" ", 3)
        if player != f"p{seat}" or int(ms) > end:
            continue
        if body.startswith(PREFIX):
            if not previous or ms != previous[0] or int(ms) <= last:
                raise ValueError("missing or repeated payment")
            yield dict(ms=int(ms), **inspect_order(previous[1], body, classes, measured, limit=limit, food=food))
            last = int(ms)
        previous = (ms, body)


def report(root, rows, classes):
    transactions, snapshots, seen = [], [], set()
    for row in rows:
        arm = row["policy"]
        seed, seat, offset, end = (int(row[k]) for k in ("seed", "seat", "offset", "sample_ms"))
        if (seed, seat, offset, arm) in seen:
            raise ValueError("duplicate trial")
        seen.add((seed, seat, offset, arm))
        path = root / f"rng{arm}{offset:02d}" / str(seed) / "game.log"
        lines = list(panel.audit.LOG.path_lines(path))
        key = {k: row[k] for k in ("seed", "seat", "policy", "offset", "sample_ms")}
        limit = arm if arm in ("eight", "pressure") else None
        food = citizen_price(lines, seat, end) if any(PREFIX in line for line in lines) else None
        buys = list(payments(lines, seat, end, classes, arm.endswith("measured"), limit=limit, food=food))
        if arm in ("home", "late") and buys:
            raise ValueError("unexpected purchase on the control")
        if arm not in ("home", "late"):
            change = int(row.get("order_ms") or 0)
            if (buys and change != buys[0]["ms"]) or (not buys and 0 < change <= end):
                raise ValueError("first changed order disagrees with first purchase")
        transactions.extend(key | v for v in buys)
        snapshots.extend(key | v for v in fleet.land_forces(lines, seat, end))
    return transactions, snapshots


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path, help="directory with the panel games.csv")
    parser.add_argument("--techs", type=Path, default=Path("data/db/dbtechtree.csv"))
    args = parser.parse_args()
    with (args.output / "games.csv").open() as f:
        purchases, snapshots = report(args.root, csv.DictReader(f), catalog(args.techs))
    panel.write(args.output / "payments.csv", purchases)
    panel.write(args.output / "land.csv", snapshots)
