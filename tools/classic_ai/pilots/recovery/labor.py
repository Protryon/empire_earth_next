"""Audit Classic citizen orders, worker targets and deliberate deletions on one seat."""
import argparse
from collections import Counter
import csv
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_losses
import game_log
import worker_orders

CITIZENS = {"1074", "1451"}
KEYS = ("orders", "under_30", "cancels", "short_steps", "short_orders", "unpaid_trimmed", "delete_steps",
        "workers_deleted", "room_above_50", "targets", "excess_wood", "last_target")


def measure(lines, seat, start, end, check_jobs=False):
    """Count queued units, keeping same-step refusals distinct from individual purchases."""
    last_citizen = last_short = last_delete = last_kill = None
    budget, goals = None, []
    totals = Counter()
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms, verb = int(event[1]), event[4]
        if ms < start or end is not None and ms > end:
            continue
        body, _, stock = event[5].partition(" | ")
        if verb == "next.cmd":
            op = body.partition(" ")[0]
            if op not in ("train", "cancel", "delete"):
                continue
            d = game_log.kv(body)
            if d["result"] == "ok":
                n = int(d["n"])
                if op == "delete":
                    last_delete = (ms, n)
                elif d["a"] in CITIZENS:
                    if op == "train":
                        last_citizen = ms
                        totals["orders"] += n
                        if int(game_log.kv(stock)["f"]) < 30:
                            totals["under_30"] += n
                    else:
                        totals["cancels"] += n
            elif op == "train" and ms == last_citizen and d["a"] not in CITIZENS and d.get("reason") == "cannot_afford":
                totals["short_steps"] += last_short != ms
                last_short = ms
                totals["short_orders"] += 1
        elif verb == "next.print":
            if body.startswith("classic_lua army.kill citizens="):
                n = int(game_log.kv(body)["citizens"])
                if last_delete != (ms, n):
                    raise ValueError(f"unmatched worker deletion at {ms}")
                last_delete = None
                last_kill = ms
                totals["delete_steps"] += 1
                totals["workers_deleted"] += n
            elif body.startswith("classic_lua labor.trim "):
                totals["unpaid_trimmed"] += int(game_log.kv(body)["cut"])
            elif check_jobs and body.startswith("classic_lua labor.reopen "):
                totals["reopened"] += int(game_log.kv(body)["add"])
            elif check_jobs and body.startswith("classic_lua labor.jobs "):
                if budget is not None:
                    raise ValueError(f"unpaired job count at {budget[0]}")
                d = game_log.kv(body)
                jobs = sum(int(d[key]) for key in ("patches", "fields", "hunt", "wood"))
                slots = jobs + int(d["spare"])
                boats, ceiling, land = (int(d[key]) for key in ("boats", "ceiling", "land_target"))
                target = min(slots + boats, ceiling)
                if land != max(0, target - boats):
                    raise ValueError(f"incorrect land target at {ms}")
                budget = ms, target, jobs, slots
                goals.append(land)
                totals["limited"] += slots + boats > ceiling
            elif body.startswith("classic_lua t="):
                d = game_log.kv(body)
                totals["targets"] += 1
                citizens, target = map(int, d["cit"].split("/"))
                totals["last_target"] = target
                if check_jobs:
                    if budget is None or budget[:2] != (ms, target):
                        raise ValueError(f"missing or mismatched worker target at {ms}")
                    # The numerator in cit is land citizens. Test against
                    # real jobs and the full reserve before the cap.
                    _, _, jobs, slots = budget
                    totals["enough_land"] += citizens >= jobs
                    totals["full_reserve"] += citizens >= slots
                    totals["above_target"] += citizens > goals[-1]
                    budget = None
                wood = int(d["gat"].split("/")[2])
                goal = int(d["want"].split("/")[1])
                if wood >= goal + 10 and int(d["stock"].split("/")[1]) >= 400:
                    totals["excess_wood"] += 1
        elif verb == "stats" and ms == last_kill:
            d = game_log.kv(body)
            totals["room_above_50"] += int(d["cap"]) - int(d["pop"]) > 50
            last_kill = None
    result = {k: totals[k] for k in KEYS}
    if check_jobs:
        if budget is not None or not goals:
            raise ValueError("incomplete job trace")
        result.update(land_median=median(goals), land_peak=max(goals), land_last=goals[-1],
                      limited=totals["limited"], enough_land=totals["enough_land"],
                      full_reserve=totals["full_reserve"], above_target=totals["above_target"],
                      reopened=totals["reopened"])
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    for flag in ("--game", "--trial"):
        source.add_argument(flag, action="append", nargs=2, metavar=("LABEL", "FOLDER"))
    parser.add_argument("--since-ms", type=int, default=0)
    parser.add_argument("--until-ms", type=int)
    parser.add_argument("--check-jobs", action="store_true",
                        help="verify the worker target against every labor.jobs report and count binding ceilings")
    args = parser.parse_args()

    def read(folder, seat, end):
        stop = args.until_ms
        if end is not None:
            stop = min(stop, end) if stop is not None else end
        if stop is not None and stop < args.since_ms:
            raise ValueError("requested interval ends before it starts")
        return dict(since_ms=args.since_ms, until_ms=stop,
                    **measure(game_log.path_lines(folder / "game.log"), seat, args.since_ms, stop, args.check_jobs))

    rows = list(crew_losses.rows(args.game or args.trial, bool(args.trial), reader=read))
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
