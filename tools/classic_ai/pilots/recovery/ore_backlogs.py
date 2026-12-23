"""Trace training payments on the step that Classic releases a metal reserve."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import budget_alarms
import game_log
import priority
import territory_rows
import window_pairs
import worker_orders


def payments(lines, names, start=3_600_000, end=2**31-1):
    """Use consecutive stock balances from the same player and update."""
    accounts = {}
    for line in lines:
        if " next next." not in line:
            continue
        ev = worker_orders.EVENT.match(line)
        if not ev or not start <= int(ev[1]) <= end:
            continue
        ms, seat, verb, body = int(ev[1]), int(ev[2]), ev[4], ev[5]
        if seat not in (1, 2):
            continue
        if verb == "next.print" and body.startswith("classic_lua reserve.release "):
            d = game_log.kv(body)
            if d["share"] != "1000" or d["pending"] != "1":
                continue
            kind = d["kind"]
            if kind not in ("iron", "gold") or d[kind] != "0":
                raise ValueError(f"invalid missing miner at {ms}")
            if seat in accounts and accounts[seat][0] == ms:
                raise ValueError(f"duplicate release at {ms}")
            initial = int(d[kind[0]])
            accounts[seat] = ms, kind, initial, initial, set()
            continue
        if seat not in accounts or accounts[seat][0] != ms:
            continue
        _, kind, initial, before, paid = accounts[seat]
        d = game_log.kv(body)
        after = int(d[kind[0]])
        if verb == "next.cmd" and body.startswith("train ") and d["result"] == "ok":
            if int(d["n"]) < 1 or int(d["b"]) < 1 or after > before:
                raise ValueError(f"unexpected training account at {ms}")
            if before != after:
                count = int(d["n"])
                site = int(d["first"])
                yield seat, ms, kind, names[d["a"]], initial, before-after, count == 1 and site in paid, count
                if count == 1:
                    paid.add(site)
        accounts[seat] = ms, kind, initial, after, paid


def summarize(folder, names):
    amounts = {}
    for seat, ms, kind, unit, initial, spent, repeat, count in payments(game_log.path_lines(folder / "game.log"), names):
        key = seat, ms, kind, initial
        record = amounts.setdefault(key, (Counter(), Counter()))
        amounts_paid, types = record
        amounts_paid["spent"] += spent
        amounts_paid["later"] += spent * repeat
        amounts_paid["temple"] += spent * (unit in ("priest", "prophet", "emissary"))
        amounts_paid["batch"] += spent * (count > 1)
        types[unit] += count
    for (seat, ms, kind, initial), (sums, units) in sorted(amounts.items()):
        yield dict(seed=int(folder.name), seat=seat, ms=ms, kind=kind, held=initial, **sums,
                   classes=" ".join(f"{k}:{v}" for k, v in sorted(units.items())))


def offers(lines, seat, end):
    for line in lines:
        if " reserve.slots " not in line:
            continue
        ev = worker_orders.EVENT.match(line)
        if not ev or int(ev[2]) != seat or int(ev[1]) > end or ev[4] != "next.print":
            continue
        d = game_log.kv(ev[5])
        if not 0 <= int(d["free"]) < int(d["n"]) or int(d["price"]) <= 0 or int(d["need"]) <= 0:
            raise ValueError(f"invalid free slot count at {ev[1]}")
        yield int(ev[1]), d


def compare(observer, trial, names):
    seed, seat = window_pairs.check(observer, trial, ["units.lua"])
    cfg, _, _, end = arrivals.source(observer)
    source = territory_rows.control_folder(cfg)
    ticks = (observer / "ticks").read_bytes()
    if not ticks or not (source / "ticks").read_bytes().startswith(ticks) or arrivals.source(trial)[3] != end:
        raise ValueError(f"mismatched control on {seed}")
    before, after = (list(game_log.path_lines(d / "game.log")) for d in (observer, trial))
    old = next(offers(before, seat, end), None)
    new = next(offers(after, seat, end), None)
    if old != new:
        raise ValueError(f"first limit did not reproduce on {seed}")
    ms, first = old or (None, {})
    result = dict(seed=seed, seat=seat, policy=trial.parent.name, ms=ms, end_ms=end)
    result.update({k: first.get(k) for k in ("kind", "class", "n", "free", "stock", "price", "need")})
    for label, lines in (("old", before), ("new", after)):
        costs = Counter()
        for player, when, kind, _, _, spent, repeated, _ in payments(lines, names, end=end):
            if player == seat:
                costs[kind] += spent
                if ms == when:
                    costs["immediate"] += spent
                    costs["later"] += spent * repeated
        result.update({label+"_"+k: costs[k] for k in ("immediate", "later", "gold", "iron")})
    return result


def coverage(folder, names):
    """Keep seats with zero metal charges in a separate count."""
    lines = list(game_log.path_lines(folder / "game.log"))
    charges = list(payments(lines, names, start=0))
    signals = Counter()
    for line in lines:
        if " reserve.release " in line:
            event = worker_orders.EVENT.match(line)
            if event and event[4] == "next.print" and event[5].startswith("classic_lua reserve.release "):
                signals[int(event[2])] += 1
    for seat in (1, 2):
        defenders = list(budget_alarms.orders(lines, seat, 2**31-1))
        yield dict(seed=int(folder.name), seat=seat, releases=signals[seat],
                   paid=sum(r[5] for r in charges if r[0] == seat), defenders=len(defenders),
                   first_ms=defenders[0][0] if defenders else None)


def voucher(lines, names, seat, ms, end):
    """What happened to the gold during the first minute and the next nine?"""
    receipt = Counter()
    for player, when, kind, unit, _, amount, _, _ in payments(lines, names, ms, min(ms+60_000, end)):
        if seat == player and kind == "gold":
            receipt["paid"] += amount
            receipt["first"] += amount * (when == ms)
            receipt["temple"] += amount * (unit in ("priest", "prophet", "emissary"))
    balance = last = staffed = None
    for line in lines:
        if " next next.view " not in line:
            continue
        ev = worker_orders.EVENT.match(line)
        if not ev or int(ev[2]) != seat or not ms < int(ev[1]) <= end:
            continue
        delay = int(ev[1])-ms
        d = game_log.kv(ev[5])
        if delay <= 60_000:
            last, balance = delay, int(d["g"])
        if staffed is None and int(d["gat"].split("/")[3]) > 0:
            staffed = delay
    row = {k: receipt[k] for k in ("first", "paid", "temple")}
    row.update(last_ms=last, gold=balance, staffed_ms=staffed)
    row.update(budget_alarms.consequences(lines, seat, ms, end))
    return row


def games(file, before, after, names):
    with file.open(newline="") as source:
        for trial in csv.DictReader(source):
            if trial["policy"] == "control":
                continue
            if trial["policy"] != after.name:
                raise ValueError("unexpected queue policy")
            seed, seat = trial["seed"], int(trial["seat"])
            end = int(trial["last_sample_ms"])
            changed = int(trial["first_changed_tick_ms"] or 0)
            new = list(game_log.path_lines(after / seed / "game.log"))
            checks = list(offers(new, seat, end))
            ms, data = checks[0] if checks else (None, {})
            if changed and (ms is None or ms > changed):
                raise ValueError(f"change before first limit at {seed}")
            stop = min(ms+600_000, end) if ms else None
            row = dict(seed=seed, seat=seat, policy=after.name, checks=len(checks), first_ms=ms,
                       changed_ms=changed or None, unit=data.get("class"), slots=data.get("free"),
                       stock=data.get("stock"), follow_ms=stop-ms if ms else None)
            for name in ("old", "new"):
                stats = dict.fromkeys(("first", "paid", "temple", "last_ms", "gold", "staffed_ms",
                                       "citizens", "deposits", "views", "empty", "peak", "army"))
                if ms is not None:
                    lines = new if name == "new" else list(game_log.path_lines(before / seed / "game.log"))
                    stats = voucher(lines, names, seat, ms, stop)
                row.update({name+"_"+k: v for k, v in stats.items()})
            yield row


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    arg = p.add_mutually_exclusive_group(required=True)
    arg.add_argument("--controls", nargs="+", type=Path)
    arg.add_argument("--coverage", nargs="+", type=Path)
    arg.add_argument("--games", type=Path, nargs=3, metavar=("SCORES", "BEFORE", "AFTER"))
    arg.add_argument("--pair", nargs=2, type=Path, action="append")
    args = p.parse_args()
    names = priority.units()
    if args.controls:
        rows = [r for d in args.controls for r in summarize(d, names)]
    elif args.coverage:
        rows = [r for d in args.coverage for r in coverage(d, names)]
    elif args.games:
        rows = list(games(*args.games, names))
    else:
        rows = [compare(*pair, names) for pair in args.pair]
    if not rows or len(rows) != len({(r["seed"], r["seat"], r.get("ms"), r.get("policy")) for r in rows}):
        p.error("missing or repeated records")
    window_pairs.write(sys.stdout, rows)
