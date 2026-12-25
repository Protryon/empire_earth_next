"""Trace each ordered bombardment of a guard tower and each paid range improvement."""
import argparse
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_counterfire as cf
import copper_mining as mining
import copper_withdraw as withdraw


def payment(line, seat):
    """An improvement has no next.cmd entry. Check the stock on the accepted purchase itself."""
    if not line or f" p{seat} next next.print classic_lua fort.range " not in line:
        return None
    event = cf.play.pressure.EVENT.match(line)
    if not event or int(event[2]) != seat:
        raise ValueError("malformed price trace")
    d = cf.play.KV(event[5].partition(" |")[0])
    price = tuple(map(int, d["price"].split("/")))
    stock = tuple(map(int, d["stock"].split("/")))
    if (len(price) != 5 or not sum(price) or min(price) < 0 or int(d["level"]) != 1
            or tuple(a-b for a, b in zip(stock, price, strict=True)) != mining.funds(line)):
        raise ValueError("unconfirmed range purchase")
    return dict(paid_ms=int(event[1]), **d)


def first_payment(control, test, game):
    seat = int(game["seat"])
    for i, (a, b) in enumerate(zip_longest(control, test)):
        if payment(a, seat):
            raise ValueError("unexpected range upgrade in control")
        if a == b:
            continue
        paid = payment(b, seat)
        if not paid or any(game.get(k) and int(game[k]) < paid["paid_ms"]
                           for k in ("tick_ms", "opponent_ms", "order_ms")):
            raise ValueError(f"range upgrade is not the first change at event {i}")
        return dict(prefix=i, **paid)
    if any(game.get(k) for k in ("tick_ms", "opponent_ms", "order_ms")):
        raise ValueError("missing range purchase in changed game")
    return None


def assignments(lines, seat, end):
    """Each row follows only the named gun until the order ends. Range is the group's minimum."""
    seen = {}

    def observe():
        for line in lines:
            yield line
            if f" p{seat} next next.print " not in line:
                continue
            e = cf.play.pressure.EVENT.match(line)
            if not e or int(e[1]) >= end:
                continue
            body = e[5].partition(" |")[0].removeprefix("classic_lua ")
            if body.startswith(("party.sent ", "push.sent ")):
                field = "members"
            elif body.startswith(("party.swap ", "push.swap ")):
                field = "new"
            elif body.startswith("group.roster "):
                field = "units"
            else:
                continue
            d = cf.play.KV(body)
            for uid in d[field].split(","):
                seen.setdefault((d["id"], uid), (int(e[1]), body.partition(" ")[0]))

    for row in cf.play.volleys(observe(), before=end):
        if row["seat"] == seat and row["type"].startswith("b_guard_tower_"):
            joined, how = seen.get((row["group"], row["gun"]), (None, None))
            if joined is not None and joined > row["ms"]:
                joined, how = None, None
            yield dict(joined=joined, observation=how, **row)


def source(roots, row):
    path = cf.panel.folder_for(roots[0], row, roots[1])
    return cf.audit.LOG.path_lines(path/"game.log")


def tower_orders(rows, roots, through_end=False):
    seen = set()
    for r in rows:
        key = {k: r[k] for k in ("seed", "offset", "policy")}
        seat = int(r["seat"])
        index = (seat, *key.values())
        if index in seen:
            raise ValueError("duplicate game")
        seen.add(index)
        end = int(r["end_ms" if through_end else "sample_ms"])
        for shot in assignments(source(roots, r), seat, end):
            yield key | dict(end=end) | shot


def compare(rows, roots):
    names = cf.play.pressure.priority.units()
    objects = cf.play.weapons.table(cf.escort.exchange.TREE.with_name("dbobjects.csv"))
    for seat, a, b in withdraw.games(rows):
        left, right = (list(source(roots, r)) for r in (a, b))
        paid = first_payment(left, right, b)
        if not paid:
            continue
        end = int(b["sample_ms"])
        for r, lines in ((a, left), (b, right)):
            totals, _, _, _ = cf.escort.fort.inspect(lines, seat, end, objects, names)
            shots = [v for v in assignments(lines, seat, end)
                     if v["gun"] == paid["gun"] and v["ms"] >= paid["paid_ms"]]
            boosted = [v for v in shots if int(v["range"]) > int(paid["range"])]
            yield dict(seed=r["seed"], seat=seat, offset=r["offset"], policy=r["policy"],
                       purchase=int(r is b), **paid, sample_ms=end, trained=totals["guns"],
                       special_orders=totals["batteries"], dead=totals["guns_lost"], orders=len(shots),
                       first_ms=shots[0]["ms"] if shots else None,
                       increased_ms=boosted[0]["ms"] if boosted else None,
                       increased_range=boosted[0]["range"] if boosted else None,
                       hits=sum(v["hits"] for v in shots), damage=sum(v["damage"] for v in shots),
                       incoming=sum(v["incoming"] for v in shots), received=sum(v["received"] for v in shots),
                       lost_on_order=sum(v["stop"] == "gun_lost" for v in shots))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", nargs=2, type=Path)
    p.add_argument("scores", type=Path)
    p.add_argument("output", type=Path)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("--through-end", action="store_true", help="count all orders in each full game")
    mode.add_argument("--payments", action="store_true", help="follow the first purchased gun in each pair")
    p.add_argument("--policy", help="only show tower orders from one arm")
    args = p.parse_args()
    if args.payments and args.policy:
        p.error("--payments compares two strategies")
    with args.scores.open(newline="") as f:
        games = [r for r in csv.DictReader(f) if not args.policy or r["policy"] == args.policy]
        out = list(compare(games, args.root) if args.payments else tower_orders(games, args.root, args.through_end))
    cf.panel.write(args.output, out)
    print(len(out), "results")
