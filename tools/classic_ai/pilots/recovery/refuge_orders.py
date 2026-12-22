"""Follow the first crew sent to a different refuge in each replay or full game."""
import argparse
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import building_pressure
import game_log
import granary_pairs
import metal_crews
import redirected_crews
import territory_rows
import worker_orders


def return_to_work(lines, seat, start, stop, crew):
    """Distinguish another retreat from a new job and a positive delivery."""
    lost, paid = set(), set()

    def window():
        for line in lines:
            event = worker_orders.EVENT.match(line)
            if not event or not (start <= int(event[1]) <= stop) or int(event[2]) != seat:
                continue
            if int(event[1]) > start:
                if event[4] == "deposit":
                    fields = game_log.kv(event[5])
                    if int(fields["amount"]) > 0:
                        paid.add(int(fields["unit"]))
                elif event[4] == "next.death" and event[5].startswith("unit=citizen "):
                    lost.add(int(game_log.kv(event[5])["id"]))
            yield line

    histories = worker_orders.order_summary(window(), seat, history_for=crew)["histories"]
    counts = dict(again=0, job=0, job_by_minute=0 if stop - start >= 60_000 else None,
                  alive_unpaid=0, unpaid_gather=0, unpaid_other_job=0, unpaid_moved_again=0)
    for worker, data in histories.items():
        orders = [o for o in data["orders"] if o["ms"] > start]
        withdrawals = [o for o in orders if o.get("withdrawal")]
        jobs = [o for o in orders if o["action"] in ("gather", "build", "repair", "wall")]
        counts["again"] += bool(withdrawals)
        if jobs:
            counts["job"] += 1
            if counts["job_by_minute"] is not None:
                counts["job_by_minute"] += jobs[0]["ms"] <= start + 60_000
        if worker not in lost and worker not in paid:
            counts["alive_unpaid"] += 1
            counts["unpaid_moved_again"] += bool(withdrawals)
            if any(o["action"] == "gather" for o in jobs):
                counts["unpaid_gather"] += 1
            elif jobs:
                counts["unpaid_other_job"] += 1
    return counts


def choices(lines, seat, end):
    for ms, verb, body in metal_crews.events(lines, seat, end):
        if verb == "next.print" and body.startswith("classic_lua militia.refuge "):
            d = game_log.kv(body)
            if int(d["n"]) < 1 or d["from"] == d["to"]:
                raise ValueError(f"invalid destination change at {ms}")
            yield ms, d


def check_command(before, after, start, first):
    """Check the first changed receipt. Workers may die before their routes separate."""
    for old, new in zip_longest(before, after):
        if old == new:
            continue
        if not first or not old or not new or old[0] != start or new[0] != start:
            break
        if not old[1].startswith("move ") or not new[1].startswith("move "):
            break
        a, b = game_log.kv(old[1]), game_log.kv(new[1])
        if (a["result"] == "ok" and first["from"] == f'{a["a"]},{a["b"]}'
                and first["to"] == f'{b["a"]},{b["b"]}' and {**a, "a": b["a"], "b": b["b"]} == b):
            return
        break
    else:
        if not first:
            return
    raise ValueError(f"first changed command does not match refuge choice at {start}")


def compared(case, logs, tick):
    seat, end = case["seat"], case["end_ms"]
    decisions = list(choices(game_log.path_lines(logs[1]), seat, end))
    start = decisions[0][0] if decisions else None
    if tick and int(tick) <= end and (start is None or int(tick) < start):
        raise ValueError(f"changed before the first redirection at {start}")

    def commands(log):
        for ms, receipt in building_pressure.commands(game_log.path_lines(log), seat):
            if ms <= end:
                yield ms, receipt

    check_command(*(commands(log) for log in logs), start, decisions[0][1] if decisions else None)
    original = None
    for key, log in zip(("from", "to"), logs, strict=True):
        data = dict(workers=None, destination=None, follow_ms=None, first_minute_lost=None,
                    group_lost=None, group_paid=None, group_deposit=None,
                    again=None, job=None, job_by_minute=None, alive_unpaid=None, unpaid_gather=None,
                    unpaid_other_job=None, unpaid_moved_again=None)
        if decisions:
            first = decisions[0][1]
            crew = redirected_crews.roster(game_log.path_lines(log), seat, start, int(first["n"]),
                                           first[key], outnumbered=False)
            if original is not None and original != crew:
                raise ValueError(f"withdrawal group changed at {start}")
            original = crew
            stop = min(start + 300_000, end)
            data.update(workers=len(crew), destination=first[key], follow_ms=stop - start,
                        **redirected_crews.follow(game_log.path_lines(log), seat, start, stop, set(crew)),
                        **return_to_work(game_log.path_lines(log), seat, start, stop, crew))
        yield dict(**case, side=key, redirects=len(decisions) if key == "to" else 0,
                   decision_ms=start, changed_ms=tick or None, **data)


def windows(pairs):
    for observer, trial in pairs:
        label = trial.parent.name
        _, (case, _) = arrivals.matched(observer, trial, observer="control", label=label)
        seat = case["seat"]
        for player in (seat, 3 - seat):
            granary_pairs.check_modules(*(territory_rows.modules(f, player) for f in (observer, trial)),
                                        ["militia.lua"] if player == seat else [])
        if (observer / "ticks").read_bytes() == (trial / "ticks").read_bytes():
            tick = None  # The neutral route observer prints additional diagnostics.
        else:
            tick, _ = granary_pairs.first_change(observer, trial)
        yield from compared(case, [observer / "game.log", trial / "game.log"], tick)


def complete(inputs):
    for (old, a), (new, b) in granary_pairs.score_pairs(inputs):
        case = dict(seed=int(old["seed"]), seat=int(old["seat"]), policy=new["policy"],
                    start_ms=int(new["first_sample_ms"]), end_ms=int(new["last_sample_ms"]))
        yield from compared(case, [a, b], new["first_changed_tick_ms"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--games", nargs=3, action="append", type=Path, metavar=("SCORES", "CONTROL", "TRIAL"))
    mode.add_argument("--window", nargs=2, action="append", type=Path, metavar=("OBSERVER", "TRIAL"))
    args = parser.parse_args()
    rows = list(windows(args.window) if args.window else complete(args.games))
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
