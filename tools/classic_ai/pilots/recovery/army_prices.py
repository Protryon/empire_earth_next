"""Pair army upgrade decisions with charges against the same observed replay."""
import argparse
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import sim_oracle
import territory_rows
import worker_orders


def resources(text):
    values = [int(x) for x in text.split("/")]
    if len(values) != 5 or min(values) < 0:
        raise ValueError(f"invalid resource amounts {text}")
    return values


def decisions(lines, seat, start, end, offers):
    pending = None
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or event[4] != "next.print":
            continue
        ms = int(event[1])
        if not start <= ms <= end:
            continue
        body, _, stock = event[5].partition(" | ")
        if not body.startswith(("classic_lua army.offer ", "classic_lua army.price ")):
            continue
        d = game_log.kv(body)
        common = dict(ms=ms, unit=d["class"], attribute=int(d["attribute"]), level=int(d["level"]),
                      units=int(d["units"]))
        after = game_log.kv(stock)
        remaining = [int(after[r]) for r in "fwsgi"]
        if body.startswith("classic_lua army.offer "):
            if pending or not offers:
                raise ValueError(f"unexpected offer at {ms}")
            row = dict(**common, slot=int(d["slot"]), maximum=int(d["max"]),
                       quoted=int(d["amount"]), result=d["result"])
            if d["result"] == "ok":
                pending = row, remaining
            else:
                yield dict(**row, epoch=None, share=None, goal=None, balance=None, cost=None, touches=None)
            continue
        amount = resources(d["cost"])
        if offers:
            if not pending or pending[1] != remaining or pending[0]["quoted"] != sum(amount) or any(
                    pending[0][k] != v for k, v in common.items()):
                raise ValueError(f"mismatched charge at {ms}")
            row = pending[0]
            pending = None
        else:
            row = dict(**common, slot=None, maximum=None, quoted=sum(amount), result="ok")
        goal = resources(d["goal"])
        share = int(d["share"])
        resources(d["balance"])
        touched = [r for r, cost, left, target in zip(("food", "wood", "stone", "gold", "iron"),
                                                      amount, remaining, goal)
                   if cost > 0 and left < target * share // 1000]
        yield dict(**row, epoch=int(d["epoch"]), share=share, goal=d["goal"],
                   balance="/".join(map(str, remaining)), cost=d["cost"], touches="/".join(touched))
    if pending:
        raise ValueError(f"unmatched approval at {pending[0]['ms']}")


def observed(folder, offers):
    config, seed, start, end = arrivals.source(folder)
    seat = config["candidate_seat"]
    original = territory_rows.control_folder(config)
    source = sim_oracle.tick_lines(original / "ticks")
    replay = sim_oracle.tick_lines(folder / "ticks")
    if (not replay or len(source) != config["checkpoint"]["ticks"] or replay != source[:len(replay)]
            or int(replay[-1][1]["ms"]) < end - 1000 or sim_oracle.tick_gap(folder / "ticks", replay)):
        raise ValueError(f"changed or incomplete observer on {seed}")
    rows = list(decisions(game_log.path_lines(folder / "game.log"), seat, start, end, offers))
    if not rows:
        raise ValueError(f"no upgrade decisions on {seed}")
    for row in rows:
        yield dict(seed=seed, seat=seat, start_ms=start, end_ms=end, matched_ticks=len(replay), **row)


def purchases(lines, seat, end):
    """Keep receipts through the earlier economic sample of a complete duel."""
    for line in lines:
        if "classic_lua army.upgrade " not in line:
            continue
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or event[4] != "next.print" or int(event[1]) > end:
            continue
        body, _, stock = event[5].partition(" | ")
        d = game_log.kv(body)
        price, limit = int(d["price"]), int(d["limit"])
        attr, replaced, units = int(d["attribute"]), int(d["replaced"]), int(d["units"])
        if not (0 < price <= limit and attr in (1, 9) and attr != replaced and units > 0):
            raise ValueError(f"invalid replacement at {event[1]}")
        after = game_log.kv(stock)
        yield dict(ms=int(event[1]), unit=d["class"], units=units, attribute=attr,
                   replaced=replaced, price=price, limit=limit, food_after=int(after["f"]))


def receipts(folder, scores):
    config = json.loads((folder / "config.json").read_text())
    seat = config.get("candidate_seat", 1)
    seed, = config["seeds"]
    position, = (r for r in scores if r["policy"] != "control"
                 and int(r["seed"]) == seed and int(r["seat"]) == seat)
    changed = position["first_changed_tick_ms"]
    end = int(position["last_sample_ms"])
    items = list(purchases(game_log.path_lines(folder / "game.log"), seat, end))
    if bool(items) != bool(changed) or items and not 0 <= int(changed) - items[0]["ms"] <= 1000:
        raise ValueError(f"first purchase and changed sample disagree on {seed}")
    for item in items:
        yield dict(seed=seed, seat=seat, end_ms=end, first_changed_tick_ms=changed, **item)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path, nargs="+")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--offers", action="store_true", help="include refusals and check each approval")
    mode.add_argument("--purchases", type=Path, help="use complete games and their paired positions CSV")
    args = parser.parse_args()
    if len({g.resolve() for g in args.games}) != len(args.games):
        parser.error("duplicate observer")
    if args.purchases:
        with args.purchases.open(newline="") as stream:
            scores = list(csv.DictReader(stream))
        samples = [r for game in args.games for r in receipts(game, scores)]
    else:
        samples = [r for game in args.games for r in observed(game, args.offers)]
    if not samples:
        parser.error("no upgrade decisions")
    out = csv.DictWriter(sys.stdout, samples[0], lineterminator="\n")
    out.writeheader()
    out.writerows(samples)
