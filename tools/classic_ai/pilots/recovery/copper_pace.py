"""Audit emergency purchases against the income and age costs visible when Classic acted."""
import argparse
from fractions import Fraction
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_temple as town
import copper_exposure as exposure

RESOURCES = ("food", "wood", "stone", "gold", "iron")


def amounts(text):
    values = list(map(int, text.split("/")))
    if len(values) != len(RESOURCES) or min(values) < 0:
        raise ValueError("invalid resource quantities")
    return dict(zip(RESOURCES, values, strict=True))


def comparison(stock, price, income, goal):
    """Recompute spending time in income periods as exact fractions."""
    extension = []
    times = {}
    for r in RESOURCES:
        left = stock[r]-price[r]
        if left < 0:
            raise ValueError("insufficient stock")
        gap = goal[r]-stock[r]
        if gap > 0 and income[r] > 0:
            times[r] = Fraction(gap, income[r])
        if price[r] and left < goal[r]:
            if income[r] < 2*price[r]:
                raise ValueError("spent more than half the income")
            if goal[r]-left > income[r]:
                extension.append(r)
    if not extension or not times:
        raise ValueError("missing a delayed refill or an independent saving estimate")
    limit = max(times, key=times.get)
    for r in extension:
        if r == limit or Fraction(goal[r]-stock[r]+price[r], income[r]) > times[limit]:
            raise ValueError("changed the estimated date of Bronze")
    return dict(limiting=limit, periods=round(float(times[limit]), 4),
                extended="/".join(extension),
                refill=round(float(max(Fraction(goal[r]-stock[r]+price[r], income[r]) for r in extension)), 4))


def budgets(lines, seat, end):
    paid = []
    town.relief.payments(lines, seat, age=2, receipts=paid, end=end)
    by_order = {(ms, r[1]): (r, stock) for ms, r, stock in paid}
    if len(by_order) != len(paid):
        raise ValueError("duplicate emergency training receipt")
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next next.print classic_lua relief.budget " not in line:
            continue
        ms = int(line.split()[1])
        if ms > end:
            continue
        data = town.audit.LOG.kv(line.partition(" |")[0])
        receipt = by_order.pop((ms, data["tech"]), None)
        balance = town.orders.STOCK.search(line)
        if not receipt or not balance or receipt[1] != balance.groups():
            raise ValueError("budget without a matching payment")
        details, _ = receipt
        army, draw, price, income = int(details[2]), details[4], int(details[5]), int(details[6])
        fields = {k: data[k] for k in ("stock", "cost", "income", "goal")}
        stock, costs, rates, goal = map(amounts, fields.values())
        if army >= 4 or costs[draw] != price or rates[draw] != income:
            raise ValueError("inconsistent army or charge")
        # Classic can train another unit earlier in the same update. Check the
        # forecast against the actual balance as well as the original view.
        after = "/".join(balance.groups())
        actual = {r: n+costs[r] for r, n in amounts(after).items()}
        forecast = comparison(stock, costs, rates, goal)
        if forecast != comparison(actual, costs, rates, goal):
            raise ValueError("earlier spending changed the refill forecast")
        yield dict(ms=ms, tech=data["tech"], unit=details[0], soldiers=army,
                   **fields, after=after, earlier=actual != stock, **forecast)


def first_change(lines, seat, row):
    """The first *different* defender need not be the first during the epoch."""
    if not row.get("order_ms") or int(row["order_ms"]) > int(row["sample_ms"]):
        return {}
    start = int(row["order_ms"])
    paid = []
    town.relief.payments(lines, seat, age=2, receipts=paid, end=start)
    receipts = [(r, stock) for ms, r, stock in paid if ms == start]
    if len(receipts) != 1:
        raise ValueError("expected one paid guard at the first change")
    fields, post = receipts[0]
    name, tech, count, slow, draw, cost, income = fields
    accepted = town.orders.TRAIN.match("next next.cmd "+row["changed"])
    threshold = {"garrison": 4, "backup": 1, "syncguard": 4, "castle": 4}[row["policy"]]
    if (not accepted or accepted[2] != tech or accepted[4] != "ok" or accepted[1] != "1" or
            accepted[3] != "1" or int(count) >= threshold):
        raise ValueError("changed order disagrees with the guard receipt")
    return dict(first_change_ms=start, change_unit=name, change_army=int(count), change_slow=slow,
                change_draw=draw, change_cost=int(cost), change_income=int(income), change_balance="/".join(post))


def audit(root, rows):
    for r in rows:
        path = root/f"rng{r['policy']}{int(r['offset']):02d}"/r["seed"]/"game.log"
        seat, end = int(r["seat"]), int(r["sample_ms"])
        lines = list(town.audit.LOG.path_lines(path))
        info = {k: r[k] for k in ("seed", "seat", "offset", "policy", "sample_ms")}
        data = exposure.saving(lines, seat, int(r["roll_ms"]) if r["roll_ms"] else None, end)
        if (r["bronze_paid_ms"] or None) != (str(data["bronze_paid_ms"]) if data["bronze_paid_ms"] else None):
            raise ValueError("different payments for Bronze")
        checks = list(budgets(lines, seat, end))
        if checks and r["policy"] != "syncguard":
            raise ValueError("unexpected synchronized training")
        if r["policy"] == "syncguard" and r["order_ms"] and int(r["order_ms"]) < end:
            if not checks or int(r["order_ms"]) != checks[0]["ms"]:
                raise ValueError("unexplained first change")
        yield info | data | dict(extended_orders=len(checks)), [info | c for c in checks]


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("games", type=Path, nargs="+")
    p.add_argument("--first", action="store_true", help="check the first different defender in each trial")
    args = p.parse_args()
    rows = {}
    for row in town.panel.stats.read(args.games):
        key = tuple(row[k] for k in ("seed", "seat", "offset", "policy", "sample_ms"))
        if rows.setdefault(key, row) != row:
            raise ValueError("inconsistent duplicate game")
    reports, charges = [], []
    for common, extra in audit(args.root, rows.values()):
        reports.append(common)
        charges.extend(extra)
    args.output.mkdir(exist_ok=True, parents=True)
    town.panel.write(args.output/"exposure.csv", reports)
    town.panel.write(args.output/"payments.csv", charges, ["seed", "seat", "offset", "policy", "sample_ms"])
    if args.first:
        orders = []
        for r in rows.values():
            if r["policy"] == "home":
                continue
            path = args.root/f"rng{r['policy']}{int(r['offset']):02d}"/r["seed"]/"game.log"
            details = first_change(town.audit.LOG.path_lines(path), int(r["seat"]), r)
            orders.append({k: r[k] for k in ("seed", "seat", "offset", "policy", "sample_ms")} | details)
        town.panel.write(args.output/"starts.csv", orders)
