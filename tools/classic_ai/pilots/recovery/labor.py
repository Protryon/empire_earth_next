"""Audit Classic citizen orders, worker targets and deliberate deletions on one seat."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_losses
import game_log
import worker_orders

KEYS = ("orders", "under_30", "cancels", "short_steps", "short_orders", "unpaid_trimmed", "delete_steps",
        "workers_deleted", "room_above_50", "targets", "excess_wood", "last_target")


def measure(lines, seat, start, end):
    """Count queued units, keeping same-step refusals distinct from individual purchases."""
    last_citizen = last_short = last_delete = last_kill = None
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
                elif d["a"] == "1074":
                    if op == "train":
                        last_citizen = ms
                        totals["orders"] += n
                        if int(game_log.kv(stock)["f"]) < 30:
                            totals["under_30"] += n
                    else:
                        totals["cancels"] += n
            elif op == "train" and ms == last_citizen and d["a"] != "1074" and d.get("reason") == "cannot_afford":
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
            elif body.startswith("classic_lua t="):
                d = game_log.kv(body)
                totals["targets"] += 1
                totals["last_target"] = int(d["cit"].split("/")[1])
                wood = int(d["gat"].split("/")[2])
                goal = int(d["want"].split("/")[1])
                if wood >= goal + 10 and int(d["stock"].split("/")[1]) >= 400:
                    totals["excess_wood"] += 1
        elif verb == "stats" and ms == last_kill:
            d = game_log.kv(body)
            totals["room_above_50"] += int(d["cap"]) - int(d["pop"]) > 50
            last_kill = None
    return {k: totals[k] for k in KEYS}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    for flag in ("--game", "--trial"):
        source.add_argument(flag, action="append", nargs=2, metavar=("LABEL", "FOLDER"))
    parser.add_argument("--since-ms", type=int, default=0)
    parser.add_argument("--until-ms", type=int)
    args = parser.parse_args()

    def read(folder, seat, end):
        stop = args.until_ms
        if end is not None:
            stop = min(stop, end) if stop is not None else end
        if stop is not None and stop < args.since_ms:
            raise ValueError("requested interval ends before it starts")
        return dict(since_ms=args.since_ms, until_ms=stop,
                    **measure(game_log.path_lines(folder / "game.log"), seat, args.since_ms, stop))

    rows = list(crew_losses.rows(args.game or args.trial, bool(args.trial), reader=read))
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
