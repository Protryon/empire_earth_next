"""Forecast an epoch payment from earlier deposits and compare the actual receipt."""
import argparse
from collections import deque
import csv
import json
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
import game_log
import worker_orders

MINUTE = 60_000
RESOURCES = ("food", "wood", "stone", "gold", "iron")


def forecast(cost, stock, income):
    """Earliest payment in milliseconds at constant gross income, with no further spending."""
    wait, slow = 0, ""
    for resource, price, held, rate in zip(RESOURCES, cost, stock, income, strict=True):
        need = price - held
        if need <= 0:
            continue
        if not rate:
            return None, resource
        ms = (need * MINUTE + rate - 1) // rate
        if ms > wait:
            wait, slow = ms, resource
    return wait, slow


def estimate(ms, fields, loads):
    minutes = [[0] * 5 for _ in range(3)]
    for time, index, n in loads:
        age = ms - time
        if 0 <= age < 3 * MINUTE:
            minutes[age // MINUTE][index] += n
    cost = game_log.five(fields["t2"])
    stock = [int(fields[k]) for k in "fwsgi"]
    one, two, three = minutes
    steady = [min(a, (a + b) // 2) for a, b in zip(one, two)]
    mean = [(a + b + c) // 3 for a, b, c in zip(one, two, three)]
    result = dict(at_ms=ms, price=fields["t2"], stock="/".join(map(str, stock)))
    for key, rates in (("last", one), ("steady", steady), ("mean", mean)):
        wait, slow = forecast(cost, stock, rates)
        result[key + "_rate"] = "/".join(map(str, rates))
        result[key + "_slow"] = slow
        result[key + "_ms"] = wait
    return result


def observations(lines, seat):
    """Use only the first priced demand report per interval. Include unpaid orders."""
    loads = deque()
    attempts = []
    pending = None
    traced = False
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms, verb, body = int(event[1]), event[4], event[5]
        if verb == "deposit":
            fields = game_log.kv(body)
            index, n = int(fields["res"]) - 2, int(fields["amount"])
            if not 0 <= index < len(RESOURCES) or n < 0:
                raise ValueError(f"invalid deposit at {ms}")
            traced = True
            loads.append((ms, index, n))
            while loads and loads[0][0] <= ms - 3 * MINUTE:
                loads.popleft()
        elif verb == "next.print" and body.startswith("classic_lua epoch.advance "):
            target = int(game_log.kv(body)["to"])
            if target >= 3:
                pending = dict(epoch=target, order_ms=ms, paid_ms=None, samples={})
                attempts.append(pending)
        elif pending and verb == "next.print" and body.startswith("classic_lua demand "):
            fields = game_log.kv(body)
            age = ms - pending["order_ms"]
            interval = age // (3 * MINUTE)
            if interval in range(3) and interval not in pending["samples"] and any(game_log.five(fields["t2"])):
                pending["samples"][interval] = estimate(ms, fields, loads)
        elif pending and verb == "next.cmd" and body.startswith("research "):
            fields = game_log.kv(body)
            if fields["result"] == "ok" and int(fields["a"]) == pending["epoch"]:
                pending["paid_ms"] = ms
                pending = None
    if not traced:
        raise ValueError("requires a full game with deposits enabled")
    for order in attempts:
        samples = order.pop("samples")
        if not samples:
            yield dict(**order, minute=None)
        for interval, point in samples.items():
            remaining = None if order["paid_ms"] is None else order["paid_ms"] - point["at_ms"]
            yield dict(**order, minute=interval * 3, remaining_ms=remaining, **point)


def rows(folders):
    seen = set()
    for folder in folders:
        config = json.loads((folder / "config.json").read_text())
        seed, = config["seeds"]
        seat = config.get("candidate_seat", 1)
        if (seed, seat) in seen:
            raise ValueError(f"duplicate game {folder}")
        seen.add((seed, seat))
        for point in observations(game_log.path_lines(folder / "game.log"), seat):
            yield dict(seed=seed, seat=seat, **point)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path, nargs="+")
    args = parser.parse_args()
    data = list(rows(args.games))
    if not data:
        parser.error("no Copper or later advance requests")
    columns = list(dict.fromkeys(k for row in data for k in row))
    writer = csv.DictWriter(sys.stdout, fieldnames=columns, lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
