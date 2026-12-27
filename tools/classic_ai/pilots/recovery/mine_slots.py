"""Verify a deposit choice or a worker substitution against the accepted gather and previous ticks."""
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import transfer_stops as survey

town = survey.town
RES = {"stone": 4, "gold": 5, "iron": 6}


def accepted(history, variant):
    """Alternate-site markers precede the order. Substitutions print only after acceptance."""
    pending, receipts, result = {}, set(), {}
    for ms, body in history:
        if body.startswith("next next.cmd gather "):
            d = survey.game_log.kv(body)
            if d["n"] == "1" and d["result"] == "ok":
                key = ms, d["first"], d["a"]
                receipts.add(key)
                if key in pending:
                    result[key] = pending[key]
        elif body.startswith("next next.print classic_lua " + variant + " "):
            d = survey.game_log.kv(body)
            key = ms, d["worker"], d["site"]
            if d["kind"] not in RES:
                raise ValueError("unexpected resource")
            if variant == "crew.local":
                if key not in receipts or d["worker"] == d["front"]:
                    raise ValueError(f"missing worker substitution receipt at {ms}")
                result[key] = d["kind"]
            else:
                if d["site"] == d["skipped"]:
                    raise ValueError("same site")
                pending[key] = d["kind"]
    return [(ms, worker, site, kind) for (ms, worker, site), kind in result.items()]


def earlier_orders(history, marked):
    """An ordinary fallback can give the same worker the same site in the same step."""
    receipts = set()
    for ms, body in history:
        if body.startswith("next next.cmd gather "):
            d = survey.game_log.kv(body)
            if d["result"] == "ok" and d["n"] == "1":
                receipts.add((ms, d["first"], d["a"]))
    matched = [int(order[:3] in receipts) for order in marked]
    return sum(matched), matched[0] if matched else None


def worker_window(history, worker, kind, start, stop):
    delivery, death, first, received = Counter(), False, None, 0
    switched = False
    for ms, body in history:
        if not start <= ms < stop:
            continue
        if body.startswith("- deposit "):
            d = survey.game_log.kv(body)
            if d["unit"] != worker:
                continue
            if death:
                raise ValueError(f"delivery after death at {ms}")
            resource, amount = int(d["res"]), int(d["amount"])
            delivery[resource] += amount
            if resource == RES[kind] and amount > 0:
                if first is None:
                    first = ms - start
                if not switched:
                    received += amount
        elif body.startswith("next next.death unit=citizen "):
            if survey.game_log.kv(body)["id"] == worker:
                death = True
        elif ms > start and body.startswith("next next.cmd gather "):
            d = survey.game_log.kv(body)
            if d["n"] == "1" and d["result"] == "ok" and d["first"] == worker:
                switched = True
    return dict(dead=int(death), paid=int(first is not None), first_ms=first, uninterrupted=received,
                same=delivery[RES[kind]], other_wood=delivery[3], own_nonwood=sum(delivery.values())-delivery[3])


def measure(root, a, b, prices, marker):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / a["seed"] / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [list(survey.game_log.path_lines(p / "game.log")) for p in paths]
    histories = [list(survey.trace(lines, seat, end)) for lines in logs]
    orders = [accepted(events, marker) for events in histories]
    if orders[0]:
        raise ValueError("control has intervention")
    also, first = earlier_orders(histories[0], orders[1])
    at, worker, site, kind = orders[1][0] if orders[1] else (None,) * 4
    ticks = [(p / "ticks").read_bytes().splitlines() for p in paths]
    town.joined_fights.verify_ticks(*ticks, at)
    for row, lines, events in zip((a, b), logs, histories, strict=True):
        result = dict(seed=a["seed"], seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                      end_ms=end, trigger=marker, orders=len(orders[1]), at_ms=at, worker=worker, site=site, kind=kind,
                      also_in_control=also, first_in_control=first)
        if at is not None:
            for seconds in (300, 600):
                stop = at + seconds * 1000
                if stop <= end:
                    data = worker_window(events, worker, kind, at, stop)
                    data.update(town.window(lines, seat, at, stop, prices))
                    result.update({f"{k}_{seconds}": value for k, value in data.items()})
        yield result


def vacancies(lines, seat):
    for line in lines:
        if f" p{seat} next next.print classic_lua crew.short " not in line:
            continue
        d = survey.game_log.kv(line)
        if int(d["goal"]) <= int(d["crew"]):
            # need is the value before assigning this group.
            continue
        fields = "worker goal crew used idle full foe recent empty reach road available offline".split()
        yield dict(at_ms=int(line.split()[1]), kind=d["kind"], wood=d["w"],
                   **{key: int(d[key]) for key in fields})


def inspect():
    import argparse
    import csv
    p = argparse.ArgumentParser(description="Check remaining mineral vacancies with an instrumented replay.")
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("base")
    p.add_argument("replay")
    p.add_argument("seeds", type=int, nargs="+")
    args = p.parse_args(sys.argv[2:])
    if len(set(args.seeds)) != len(args.seeds) or args.base == args.replay:
        p.error("expected unique seeds and two different policies")
    rows = []
    for seed in args.seeds:
        seat = 1 + seed % 2
        a, b = (args.root / str(seed) / f"{seat}-{tag}" for tag in (args.base, args.replay))
        for folder in (a, b):
            if not (folder / "economy.json").is_file():
                raise ValueError(f"incomplete game {folder}")
        ticks = (a / "ticks").read_bytes()
        if not ticks or ticks != (b / "ticks").read_bytes():
            raise ValueError(f"diagnostic changed game {seed}")
        for row in vacancies(survey.game_log.path_lines(b / "game.log"), seat):
            rows.append(dict(seed=seed, seat=seat, **row))
    if not rows:
        p.error("no vacancies")
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    if sys.argv[1:2] == ["inspect"]:
        inspect()
    else:
        survey.report(__doc__, measure, choices=("crew.alternate", "crew.local"))
