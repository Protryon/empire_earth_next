"""Measure who avoided the first changed stop orders and what the same workers delivered."""
import argparse
from collections import Counter, defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_alarms as town

game_log = town.local_bank.duel.game_log


def trace(lines, seat, end):
    for line in lines:
        if f" p{seat} " not in line or not (m := town.local_bank.TRACE.match(line)) or int(m[2]) != seat:
            continue
        ms = int(m[1])
        if ms <= end:
            yield ms, m[3].partition(" |")[0]


def stops(events):
    result = defaultdict(list)
    for ms, body in events:
        if body.startswith("next next.cmd stop "):
            d = game_log.kv(body)
            if d["result"] == "ok" and d["n"] == "1":
                result[ms].append(int(d["first"]))
    return result


def first(before, after):
    for ms in sorted(before.keys() | after.keys()):
        old, new = before.get(ms, []), after.get(ms, [])
        if old != new:
            if not old or len(new) >= len(old) or old[:len(new)] != new or len(set(old)) != len(old):
                raise ValueError(f"expected fewer accepted stops in the same order at {ms}")
            return ms, old[len(new):]
    return None, []


def outcomes(events, workers, start, stop):
    """Do not exclude later deaths or job changes. Each original member counts once."""
    totals, paid = Counter(), set()
    for ms, body in events:
        if not start <= ms < stop:
            continue
        if body.startswith("- deposit "):
            d = game_log.kv(body)
            worker, kind, amount = int(d["unit"]), int(d["res"]), int(d["amount"])
            if worker in workers and amount > 0:
                paid.add(worker)
                totals[kind] += amount
        elif body.startswith("next next.death unit=citizen "):
            if int(game_log.kv(body)["id"]) in workers:
                totals["deaths"] += 1
        elif body.startswith("next next.cmd stop "):
            d = game_log.kv(body)
            if d["result"] == "ok" and d["n"] == "1" and int(d["first"]) in workers:
                totals["stops"] += 1
    return dict(paid=len(paid), stops=totals["stops"], dead=totals["deaths"], kept_wood=totals[3],
                kept_metal=totals[5] + totals[6], kept_nonwood=sum(totals[r] for r in (2, 4, 5, 6)))


def measure(root, a, b, prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / a["seed"] / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [list(game_log.path_lines(p / "game.log")) for p in paths]
    events = [list(trace(lines, seat, end)) for lines in logs]
    commands = [stops(log) for log in events]
    at, crew = first(*commands)
    ticks = [(p / "ticks").read_bytes().splitlines() for p in paths]
    town.joined_fights.verify_ticks(*ticks, at)
    for row, lines, history, orders in zip((a, b), logs, events, commands, strict=True):
        result = dict(seed=a["seed"], seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                      end_ms=end, total_stops=sum(map(len, orders.values())), at_ms=at, count=len(crew),
                      workers=" ".join(map(str, crew)))
        if at is not None:
            for seconds in (300, 600):
                stop = at + seconds * 1000
                if stop <= end:
                    data = outcomes(history, crew, at, stop)
                    data.update(town.window(lines, seat, at, stop, prices))
                    result.update({f"{k}_{seconds}": value for k, value in data.items()})
        yield result


def report(description, compare, choices=None):
    p = argparse.ArgumentParser(description=description)
    if choices:
        p.add_argument("marker", choices=choices)
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("panels", type=Path, nargs="+")
    args = p.parse_args()
    extra = [args.marker] if choices else []
    prices = town.exchange.prices()
    rows, seen = [], set()
    for path in args.panels:
        with path.open() as stream:
            it = town.town_traffic.paired(list(csv.DictReader(stream)))
            for a, b in zip(it, it, strict=True):
                key = a["seed"], a["seat"], a["policy"], b["policy"]
                if key in seen:
                    raise ValueError("duplicate comparison")
                seen.add(key)
                rows.extend(compare(args.root, a, b, prices, *extra))
    if not rows:
        p.error("no pairs")
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=dict.fromkeys(k for row in rows for k in row), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    report(__doc__, measure)
