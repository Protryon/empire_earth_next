"""Compare orders, crews and income when Classic cannot finish a town upgrade."""
import argparse
from collections import Counter, defaultdict
from pathlib import Path
import sys
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import metal_crews
import territory_rows
import window_pairs
import worker_orders


class Order(NamedTuple):
    ms: int
    target: int
    ids: tuple
    offer: dict | None


def orders(lines, seat, end):
    parts, waiting, sent = [], [], []
    pending = None
    for ms, verb, body in metal_crews.events(lines, seat, end):
        if verb == "next.print" and body.startswith("classic_lua promote.offer "):
            if pending:
                raise ValueError(f"overlapping dispatch at {ms}")
            pending = ms, game_log.kv(body)
        elif verb == "next.print" and body.startswith("classic_lua promote.wait "):
            d = game_log.kv(body)
            waiting.append((ms, int(d["id"]), int(d["room"]), int(d["first"]), int(d["orders"])))
        elif verb == "next.members" and body.startswith("garrison "):
            d = game_log.kv(body)
            parts.append((ms, "garrison", d["ids"], tuple(map(int, d["units"].split(",")))))
        elif verb == "next.cmd" and body.startswith("garrison "):
            d = game_log.kv(body)
            target = int(d["a"])
            group = worker_orders.selection(parts, ms, "garrison", d) if parts else []
            parts.clear()
            if pending and (pending[0] != ms or int(pending[1]["id"]) != target):
                raise ValueError(f"wrong garrison receipt at {ms}")
            if d["result"] == "ok":
                if not group and d["n"] == "1":
                    group = [int(d["first"])]
                if not group or pending and (len(group) != int(pending[1]["n"])
                                              or group[0] != int(pending[1]["first"])):
                    raise ValueError(f"missing or changed crew at {ms}")
                sent.append(Order(ms, target, tuple(group), pending[1] if pending else None))
            pending = None
    if parts or pending:
        raise ValueError("unmatched garrison order")
    return sent, waiting


def totals(folder):
    seed = int(folder.name)
    for seat in (1, 2):
        counts = Counter()
        sizes = Counter()
        times = defaultdict(list)
        lines = (line for line in game_log.path_lines(folder / "game.log") if " garrison " in line)
        for order in orders(lines, seat, 2**31-1)[0]:
            if order.ms >= 3_600_000:
                counts[order.target] += 1
                sizes[order.target] += len(order.ids)
                times[order.target].append(order.ms)
        top = max(counts, key=counts.get) if counts else None
        span = times[top] if top else []
        yield dict(seed=seed, seat=seat, sites=len(counts), orders=sum(counts.values()),
                   dispatched=sum(sizes.values()), once=counts_of(counts, 1), twice=counts_of(counts, 2),
                   over20=sum(n > 20 for n in counts.values()), busiest=top, peak=counts[top],
                   peak_dispatched=sizes[top], first_ms=span[0] if span else None, last_ms=span[-1] if span else None)


def counts_of(counts, n):
    return sum(size == n for size in counts.values())


def near(offer):
    origin, site = (tuple(map(int, offer[k].split(","))) for k in ("from", "pos"))
    if len(origin) != 2 or len(site) != 2:
        raise ValueError("missing worker or building coordinates")
    return sum((x-y)**2 for x, y in zip(origin, site)) <= 100


def crew_result(lines, seat, end, sent, ms, target, people):
    """First-minute control crew in both games. An off-map removal need not be a promotion."""
    order_count = assigned = off_map = killed = deposits = store = linked = 0
    times = defaultdict(list)
    cutoff = min(end, ms + 600_000)
    for order in sent:
        if order.ms >= ms and order.target == target:
            order_count += 1
            assigned += len(order.ids)
        for unit in order.ids:
            times[unit].append((order.ms, order.target))
    for t, verb, body in metal_crews.events(lines, seat, end):
        if t < ms:
            continue
        if verb == "deposit":
            d = game_log.kv(body)
            value = int(d["amount"])
            if int(d["store"]) == target:
                store += value
            if t <= cutoff and int(d["unit"]) in people:
                deposits += value
        elif verb == "next.death" and body.startswith("unit=citizen "):
            d = game_log.kv(body)
            unit = int(d["id"])
            if game_log.off_map_citizen(body):
                last = next(((at, site) for at, site in reversed(times[unit]) if at <= t), None)
                if last and last[1] == target and t-last[0] <= 120_000:
                    linked += 1
                off_map += t <= cutoff and unit in people
            elif t <= cutoff and unit in people and d["killer"].startswith(f"{3-seat}:"):
                killed += 1
    return dict(orders=order_count, assigned=assigned, linked=linked, store=store,
                deposited=deposits, off_map=off_map, killed=killed)


def compare(observer, trial):
    seed, seat = window_pairs.check(observer, trial, ["civ.lua"])
    cfg, _, _, end = arrivals.source(observer)
    ticks = (observer / "ticks").read_bytes()
    old = territory_rows.control_folder(cfg)
    if not ticks or not (old / "ticks").read_bytes().startswith(ticks) or arrivals.source(trial)[3] != end:
        raise ValueError(f"mismatched control or cutoff on {seed}")
    logs = [folder / "game.log" for folder in (observer, trial)]
    (control, before), (revised, waits) = [orders(game_log.path_lines(log), seat, end) for log in logs]
    if before or not waits:
        raise ValueError(f"expected a wait in the trial only on {seed}")
    ms, target, room, first, count = waits[0]
    prior = [o for o in control if o.ms < ms]
    if [(o.ms, o.target, o.ids) for o in prior] != [(o.ms, o.target, o.ids) for o in revised if o.ms < ms]:
        raise ValueError(f"changed dispatch before pause on {seed}")
    attempts = [o for o in control if o.target == target and o.ms >= first]
    stopped = [o for o in attempts if o.ms == ms]
    if (not stopped or not attempts or attempts[0].ms != first or sum(o.ms < ms for o in attempts) != count
            or any(o.offer is None or int(o.offer["room"]) != room for o in attempts if o.ms <= ms)
            or any(o.ms == ms and o.target == target for o in revised)):
        raise ValueError(f"wait does not match the original order on {seed}")
    site = stopped[0].offer
    local = sum(near(o.offer) for o in attempts if o.ms < ms)
    if trial.parent.name == "doornear" and (local < 20 or ms-first < 120_000):
        raise ValueError(f"insufficient evidence for a blocked entrance on {seed}")
    steady = [o for o in attempts if o.offer and int(o.offer["room"]) == room]
    pos, repeats = Counter(o.offer["from"] for o in steady).most_common(1)[0]
    people = {unit for o in attempts if ms <= o.ms < ms + 60_000 for unit in o.ids}
    row = dict(seed=seed, seat=seat, policy=trial.parent.name, end_ms=end, pauses=len(waits),
               ms=ms, target=target, site=site["type"], at=site["pos"], held=site["held"], room=room,
               first_ms=first, prior=count, prior_near=local, steady=len(steady), origin=pos, repeats=repeats,
               people=len(people), follow_ms=min(600_000, end-ms))
    for role, sent, log in zip(("old", "new"), (control, revised), logs, strict=True):
        result = crew_result(game_log.path_lines(log), seat, end, sent, ms, target, people)
        row.update({role + "_" + k: v for k, v in result.items()})
    return row


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    arg = p.add_mutually_exclusive_group(required=True)
    arg.add_argument("--controls", nargs="+", type=Path)
    arg.add_argument("--pair", nargs=2, type=Path, action="append", metavar=("OBSERVER", "TRIAL"))
    args = p.parse_args()
    if args.controls:
        rows = [r for folder in args.controls for r in totals(folder)]
    else:
        rows = [compare(*pair) for pair in args.pair]
    if not rows or len(rows) != len({(r["seed"], r["seat"], r.get("policy")) for r in rows}):
        p.error("missing or repeated comparisons")
    window_pairs.write(sys.stdout, rows)
