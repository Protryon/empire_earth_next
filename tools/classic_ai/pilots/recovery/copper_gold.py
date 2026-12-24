"""Audit gold spending when an opening town lacks miners during its Copper advance."""
import argparse
from collections import Counter
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_openings as opening
import copper_scores as audit

GATE = re.compile(r"next next\.print classic_lua reserve\.slots kind=(?:gold|iron) class=(\w+) "
                  r"n=(\d+) free=(\d+) stock=(\d+) price=(\d+) need=(\d+) ")
HOLD = re.compile(r"next next\.print classic_lua reserve\.shelter gap=(-?\d+) gold=(\d+) "
                  r"until=(\d+) army=(\d+) item=(\w+) ")
UNITS = {1077: "prophets", 2009: "slingers", 2024: "spearmen", 2001: "rafts"}


def gates(lines, seat):
    checks = []
    for line in lines:
        if line.startswith("EE-AI ") and f" p{seat} next next.print classic_lua reserve.shelter " in line:
            _, ms, _, body = line.split(" ", 3)
            m = HOLD.match(body)
            stock = audit.copper_orders.STOCK.search(body)
            if not m or not stock or not 0 < int(m[3])-int(ms) <= 90_000:
                raise ValueError("invalid grace period")
            checks.append((int(ms), m[5], int(stock[4]), int(m[1])))
            continue
        if not line.startswith("EE-AI ") or f" p{seat} next next.print classic_lua reserve.slots " not in line:
            continue
        _, ms, _, body = line.split(" ", 3)
        m = GATE.match(body)
        if not m or int(m[2]) <= int(m[3]) or min(int(m[5]), int(m[6])) <= 0:
            raise ValueError("invalid gold reservation")
        checks.append((int(ms), m[1], int(m[4]), int(m[6])))
    return checks


def transactions(lines, seat, start, end):
    """The view's stock is a snapshot. Use actual receipts to follow the balance."""
    paid = Counter()
    last = None
    first_drop, first_next, gold = None, None, 0
    next_orders = []
    fallen = 0
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} " not in line:
            continue
        _, ms, player, body = line.split(" ", 3)
        ms = int(ms)
        if player != f"p{seat}" or not start <= ms < end:
            continue
        if ms == start and body.startswith("next next.print classic_lua reserve.shelter "):
            balances = audit.copper_orders.STOCK.search(body)
            if not balances:
                raise ValueError("reservation without balances")
            last = tuple(map(int, balances.groups()))
        if body.startswith("next next.cmd "):
            stock = audit.copper_orders.STOCK.search(body)
            if not stock:
                raise ValueError("command without balances")
            if ms == start:
                last = tuple(map(int, stock.groups()))
            if body.startswith("next next.cmd train "):
                order = audit.copper_orders.TRAIN.match(body)
                if not order:
                    raise ValueError("train command format")
                if order[4] != "ok":
                    continue
                n, tech, requested = map(int, order.groups()[:3])
                if not n or n != requested:
                    raise ValueError("partial train order")
                if ms == start:
                    paid[tech] += n
                elif tech in (1077, 2009):
                    if first_next is None:
                        first_next = ms
                    if ms == first_next:
                        next_orders.append((tech, n, int(stock[4])))
        elif body.startswith("- deposit "):
            deposit = audit.copper_orders.DEPOSIT.match(body)
            if not deposit:
                raise ValueError("unrecognized deposit")
            if deposit[1] == "5":
                first_drop = first_drop or ms
                gold += int(deposit[2])
        elif body.startswith("next next.death unit=citizen ") and " doing=gold " in body:
            fallen += 1
    if not last:
        raise ValueError("no balances at the gold decision")
    return dict(**{name: paid[k] for k, name in UNITS.items()},
                other_orders=sum(count for k, count in paid.items() if k not in UNITS),
                after_food=last[0], after_wood=last[1], after_gold=last[3], after_iron=last[4],
                next_ms=first_next, next_prophets=sum(n for k, n, _ in next_orders if k == 1077),
                next_slingers=sum(n for k, n, _ in next_orders if k == 2009),
                gold_after_next=next_orders[-1][2] if next_orders else None,
                new_gold_ms=first_drop, gold_after=gold, doing_gold_deaths=fallen)


def comparison(root, seed, choices):
    arms = {"home": (root, ())}
    arms.update({name: (root, ("units.lua",)) for name in choices})
    groups, _ = opening.load_openings(seed, arms, [0])
    games = [g[0] for g in groups.values()]
    base = games[0]
    end = min(max(g.game[2][base.seat]) for g in games)
    clock = base.game[2][base.seat][end]["ms"]
    records = [gates(audit.LOG.path_lines(g.path/"game.log"), base.seat) for g in games]
    if records[0]:
        raise ValueError("gold control has an active pilot")
    first = {record[0] for record in records if record}
    if len(first) > 1:
        raise ValueError("different first reservations require separate comparisons")
    start, unit, stock, need = next(iter(first), (None, None, None, None))
    for g, checks in zip(games, records, strict=True):
        if not checks and g is not base:
            audit.check_replay(base, g.path)
        row = audit.position(g, end)
        diff = audit.compare(g, base, earliest=start or clock)
        if clock != row["sample_ms"]:
            raise ValueError("unequal gold comparison")
        lines = list(audit.LOG.path_lines(g.path/"game.log"))
        time = opening.orders(lines, base.seat, row["end_ms"])
        if checks and (not time["request_ms"] or start < time["request_ms"] or
                       start >= (time["pay_ms"] or row["end_ms"])):
            raise ValueError("gold decision outside Copper reserve period")
        age = g.game[3][base.seat]
        details = dict(gates=len(checks), first_gate_ms=start, last_gate_ms=checks[-1][0] if checks else None,
                       unit=unit, before_gold=stock, missing_gold=need,
                       got_copper_ms=age.get(2), got_bronze_ms=age.get(3))
        if start is not None and start < clock:
            details.update(transactions(lines, base.seat, start, clock))
            later = [s["ms"] for s in g.game[2][g.seat].values() if start <= s["ms"] <= clock and s["gather_gold"]]
            info = audit.copper_orders.observations(lines, g.seat, start, clock, start)
            details.update(miners_ms=min(later, default=None), duration_ms=min(clock-start, 600_000),
                           loss_10=info["dead"], kills_10=info["kills"], deposits_10=info["deposits"])
        yield row | diff | time | details


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("seeds", nargs="+", type=int)
    p.add_argument("--changes", nargs="+",
                   default=["temple", "worship", "mint", "shield", "vault", "levy", "shelter", "respite"])
    group = p.add_mutually_exclusive_group()
    group.add_argument("--plan", action="store_true")
    group.add_argument("--longer", type=Path)
    args = p.parse_args()
    if (len(set(args.seeds)) != len(args.seeds) or len(set(args.changes)) != len(args.changes)
            or "home" in args.changes):
        p.error("use distinct seeds and alternatives")
    rows = [r for seed in args.seeds for r in comparison(args.root, seed, args.changes)]
    opening.output(rows, {r["policy"]: args.root for r in rows}, plan=args.plan, longer=args.longer)
