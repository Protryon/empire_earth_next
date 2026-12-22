"""Audit redirected cutters and compare the first batch in matched Classic starts."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrival_paths
import arrivals
import economy_windows
import granary_pairs
import game_log
import worker_orders


def redirects(lines, seat, cutoff, *, local=False):
    """The trace describes a choice. A matching receipt tells us if the order took effect."""
    pending = None
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > cutoff:
            continue
        ms, verb, body = int(event[1]), event[4], event[5].partition(" | ")[0]
        if local and verb == "next.print" and body.startswith("classic_lua crew.near "):
            fields = game_log.kv(body)
            x, y = map(int, fields["at"].split(","))
            tx, ty = map(int, fields["dest"].split(","))
            u, v = map(int, fields["localpos"].split(","))
            if pending or fields["tree"] == fields["to"] or (x-tx)**2 + (y-ty)**2 <= 144 or (x-u)**2 + (y-v)**2 > 100:
                raise ValueError(f"invalid local tree or missing receipt at {ms}")
            pending = ms, int(fields["worker"]), int(fields["tree"]), int(fields["to"])
        elif not local and verb == "next.print" and body.startswith("classic_lua arrival.split "):
            fields = game_log.kv(body)
            if pending or not int(fields["before"]) >= 6 > int(fields["after"]) >= 0:
                raise ValueError(f"invalid crew counts or missing receipt at {ms}")
            if fields["from"] == fields["to"]:
                raise ValueError(f"unchanged tree at {ms}")
            pending = ms, int(fields["id"]), int(fields["from"]), int(fields["to"])
        elif pending and verb == "next.cmd":
            f = game_log.kv(body)
            if not body.startswith("gather ") or f["n"] != "1" or (ms, int(f["first"]), int(f["a"])) != (
                    pending[0], pending[1], pending[3]):
                raise ValueError(f"wrong gather receipt at {ms}")
            yield (*pending, f["result"] == "ok")
            pending = None
    if pending:
        raise ValueError(f"missing gather receipt at {pending[0]}")


def first_loads(lines, seat, start, targets):
    """Follow the first cutters for five minutes, with and without changes of orders."""
    if not targets:
        return dict(returned=None, wood_before_reassignment=None, new_order_2m=None,
                    wood_in_two_minutes=None, wood_in_five_minutes=None)
    end = start + 300_000
    loads = []

    def scan():
        for line in lines:
            event = worker_orders.EVENT.match(line)
            if not event or int(event[2]) != seat or int(event[1]) > end:
                continue
            yield line
            if event[4] == "deposit" and int(event[1]) > start:
                f = game_log.kv(event[5])
                if f["res"] == "3" and int(f["unit"]) in targets and int(f["amount"]) > 0:
                    loads.append((int(event[1]), int(f["unit"]), int(f["amount"])))

    data = worker_orders.order_summary(scan(), seat, history_for=targets, include_interruptions=True)
    if any(r["unidentified"] for r in data["interruptions"].values()):
        raise ValueError("worker recall without a roster")
    until = {}
    for worker, target in targets.items():
        orders = data["histories"][worker]["orders"]
        matches = [i for i, r in enumerate(orders)
                   if r["ms"] == start and r["action"] == "gather" and r["a"] == target]
        if len(matches) != 1:
            raise ValueError(f"expected one matching order for {worker} at {start}")
        i = matches[0] + 1
        until[worker] = orders[i]["ms"] if i < len(orders) else end + 1
    paid = [(worker, amount) for ms, worker, amount in loads if ms < until[worker]]
    return dict(returned=len({w for w, _ in paid}), wood_before_reassignment=sum(n for _, n in paid),
                new_order_2m=sum(t <= start + 120_000 for t in until.values()),
                wood_in_two_minutes=sum(n for t, _, n in loads if t <= start + 120_000),
                wood_in_five_minutes=sum(n for _, _, n in loads))


def local_trees(watch, change):
    """Follow identical IDs for the first decision, then count recruits in the changed game."""
    pair = list(arrivals.matched(watch, change, observer="control", label="sidelog"))
    case, _ = pair[1]
    seat, cutoff = case["seat"], case["end_ms"]
    moves = list(redirects(game_log.path_lines(change / "game.log"), seat, cutoff, local=True))
    accepted = [r for r in moves if r[4]]
    start = accepted[0][0] if accepted else None
    batch = [r for r in accepted if r[0] == start]
    if len({r[1] for r in batch}) != len(batch):
        raise ValueError("repeated worker in the first batch")
    if start is not None and start + 300_000 > cutoff:
        raise ValueError("missing five minutes of follow-up for the first batch")
    for i, (info, folder) in enumerate(pair):
        log = folder / "game.log"
        targets = {r[1]: r[2 + i] for r in batch}
        loads = first_loads(game_log.path_lines(log), seat, start, targets)
        cutters = set(r[1] for r in accepted) if i else set()
        recruits = [r for r in arrival_paths.paths(game_log.path_lines(log), seat, info["start_ms"], cutoff)
                    if r["worker"] in cutters and any(w == r["worker"] and r["born_ms"] <= t < r["stop_ms"]
                                                     for t, w, *_ in accepted)]
        outcomes = {key: sum(r["outcome"] == key for r in recruits) for key in ("delivered", "lost", "off_map", "pending")}
        yield dict(**info, first_redirect_ms=start, first_batch=len(batch), **loads, requests=len(moves) if i else 0,
                   accepted=len(accepted) if i else 0, cutters=len(cutters), before_first=len(recruits), **outcomes)


def compare(control, candidate, prices):
    folders = control, candidate
    rows = [r for r, _ in granary_pairs.compare(*folders, prices, "splitwood", ("econ.lua",))]
    old, new = rows
    seat = new["seat"]
    start, stop = int(old["first_sample_ms"]), int(old["last_sample_ms"])
    logs = [p / "game.log" for p in folders]
    moves = list(redirects(game_log.path_lines(logs[1]), seat, stop))
    accepted = [r for r in moves if r[4]]
    if next(redirects(game_log.path_lines(logs[0]), seat, stop), None):
        raise ValueError(f"unexpected redirect in {control}")
    ms = accepted[0][0] if accepted else None
    if ms is None and new["first_changed_tick_ms"] is not None:
        raise ValueError(f"simulation changed without an accepted redirect in {candidate}")
    if moves and (not new["copper_ms"] or int(new["copper_ms"]) > moves[0][0]):
        raise ValueError(f"redirect before Copper in {candidate}")
    if ms is not None and ms > stop - 300_000:
        raise ValueError(f"invalid starting age or incomplete follow-up for {candidate}")
    batch = [r for r in accepted if r[0] == ms]
    if len({r[1] for r in batch}) != len(batch):
        raise ValueError(f"duplicate first order in {candidate}")
    for i, (row, log) in enumerate(zip(rows, logs, strict=True)):
        result = {key: row[key] for key in ("seed", "seat", "policy", "first_changed_tick_ms")}
        result.update(first_redirect_ms=ms, first_batch=len(batch), requests=len(moves) if i else 0,
                      accepted=len(accepted) if i else 0, cutters=len({r[1] for r in accepted}) if i else 0)
        targets = {r[1]: r[2 + i] for r in batch}
        result.update(first_loads(game_log.path_lines(log), seat, ms, targets))
        # Use the same start and cutoff as the paired scores, including early losses.
        _, _, sides, _ = economy_windows.local_duel.read(log)
        samples = sides[seat]
        a, b = (next(k for k, s in samples.items() if s["ms"] == t) for t in (start, stop))
        if (samples[a]["ms"], samples[b]["ms"]) != (int(row["first_sample_ms"]), int(row["last_sample_ms"])):
            raise ValueError("different observation periods")
        minutes = economy_windows.activity(samples, a, b, "gather_wood")
        used = row["wood"] + samples[a]["stock_wood"] - samples[b]["stock_wood"]
        result.update(cutoff_ms=stop, cutter_minutes=minutes, delivered_wood=row["deposited_wood"],
                      net_wood_use=used, stock_wood=samples[b]["stock_wood"])
        yield result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pair", required=True, type=Path, action="append", nargs=2, metavar=("OLD", "NEW"))
    parser.add_argument("--local", action="store_true", help="compare nearby tree choices in verified replays")
    args = parser.parse_args()
    if args.local:
        rows = [row for old, new in args.pair for row in local_trees(old, new)]
    else:
        prices = granary_pairs.bank.exchange.prices()
        rows = [row for old, new in args.pair for row in compare(old, new, prices)]
    if len({(row["seed"], row["seat"], row["policy"]) for row in rows}) != len(rows):
        parser.error("duplicate comparison")
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
