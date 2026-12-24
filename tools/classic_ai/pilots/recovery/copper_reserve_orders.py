"""Match emergency reserve spending to accepted orders and recheck the available stock."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_recruits as recruits

panel = recruits.panel
PREFIX = "next next.print classic_lua guard.danger "
KEYS = ("seed", "seat", "policy", "offset", "sample_ms")


def rule(stock, cost, goal, income, food, buffer):
    """Identify the exception needed at the decision or at the actual time of payment."""
    if stock[0] - cost[0] < 2*food or any(p > v for p, v in zip(cost, stock, strict=True)):
        return "cash"
    if not any(t > v+3*r for t, v, r in zip(goal, stock, income, strict=True)):
        return "near"
    selected = "normal"
    for price, have, target, rate in zip(cost, stock, goal, income, strict=True):
        deficit = target-(have-price)
        if price <= 0 or deficit <= 0:
            continue
        if rate < 2*price:
            if not buffer or have < 6*price:
                return "blocked"
            selected = "buffer"
        elif rate < deficit and selected == "normal":
            selected = "earn"
    return selected


def inspect(command, receipt, classes, food, arm):
    train = recruits.orders.TRAIN.match(command)
    paid = recruits.orders.STOCK.search(command)
    detail = recruits.orders.STOCK.search(receipt)
    if (not train or (train[1], train[3], train[4], train[5]) != ("1", "1", "ok", "none")
            or not paid or not detail or paid.groups() != detail.groups()):
        raise ValueError("expected a paid training order for one defender")
    fields = panel.audit.LOG.kv(receipt.partition(" | ")[0])
    ids = {k: int(fields[k]) for k in ("tech", "army", "age", "threat", "strength")}
    if (arm not in ("earn", "buffer") or int(train[2]) != ids["tech"] or classes.get(ids["tech"]) != fields["class"]
            or not 0 <= ids["army"] < 4 or ids["age"] not in (3, 4) or ids["threat"] <= ids["strength"]):
        raise ValueError("ineligible additional defender")
    resources = ("stock", "price", "goal", "income")
    stock, price, goal, income = [recruits.supply.force_supply.amounts(fields[k]) for k in resources]
    reason = rule(stock, price, goal, income, food, arm == "buffer")
    if reason not in ("earn", "buffer"):
        raise ValueError(f"payment did not require the recorded exception: {reason}")
    after = tuple(map(int, paid.groups()))
    before = tuple(v+c for v, c in zip(after, price, strict=True))
    at_payment = rule(before, price, goal, income, food, arm == "buffer")
    return dict(**ids, unit=fields["class"], citizen_food=food, cost=sum(price), reason=reason,
                **{k: fields[k] for k in resources}, after="/".join(map(str, after)),
                changed_stock=int(stock != before), at_payment=at_payment)


def payments(lines, seat, end, arm, classes, food):
    previous = None
    last = -1
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} " not in line:
            continue
        _, ms, player, body = line.split(" ", 3)
        if player != f"p{seat}" or int(ms) > end:
            continue
        if body.startswith(PREFIX):
            if not previous or ms != previous[0] or int(ms) <= last:
                raise ValueError("missing or repeated emergency payment")
            yield dict(ms=int(ms), **inspect(previous[1], body, classes, food, arm))
            last = int(ms)
        previous = ms, body


def report(root, rows, classes):
    seen = set()
    for r in rows:
        key = {k: r[k] for k in KEYS}
        if tuple(key.values())[:4] in seen:
            raise ValueError("duplicate game")
        seen.add(tuple(key.values())[:4])
        seat, end = int(r["seat"]), int(r["sample_ms"])
        path = root/f'rng{r["policy"]}{int(r["offset"]):02d}'/r["seed"]/"game.log"
        lines = list(panel.audit.LOG.path_lines(path))
        food = recruits.citizen_price(lines, seat, end) if any(PREFIX in line for line in lines) else None
        buys = list(payments(lines, seat, end, r["policy"], classes, food))
        start = int(r.get("order_ms") or 0)
        if (buys and buys[0]["ms"] != start) or (not buys and 0 < start <= end):
            raise ValueError(f"first command does not match first emergency payment at {path}")
        for buy in buys:
            yield key | buy


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("folder", type=Path)
    p.add_argument("--tree", type=Path, default=Path("data/db/dbtechtree.csv"))
    args = p.parse_args()
    classes = recruits.catalog(args.tree)
    games = panel.stats.read([args.folder/"games.csv"])
    panel.write(args.folder/"payments.csv", list(report(args.root, games, classes)), KEYS)
