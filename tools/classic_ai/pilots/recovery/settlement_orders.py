"""Separate lost Settlements, canceled construction and deliveries to new drop sites."""
import argparse
from collections import Counter
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import building_pressure
import crew_losses
import game_log
import granary_pairs
import territory_rows
import worker_orders


def measure(lines, seat, end):
    buildings, _ = building_pressure.production_ids()
    starts, lost, deleted = {}, [], set()
    stores, sites, values = Counter(), Counter(), Counter()
    for line in lines:
        if not any(part in line for part in (" building.lost ", " next.cmd build ", " next.cmd delete ",
                                             " deposit ", " storage.gold ")):
            continue
        e = worker_orders.EVENT.match(line)
        if not e or int(e[2]) != seat or int(e[1]) > end:
            continue
        ms = int(e[1])
        d = game_log.kv(e[5])
        if e[4] == "building.lost" and d["unit"] == "b_settlement":
            lost.append((ms, d))
        elif e[4] == "next.cmd" and d["result"] == "ok":
            if e[5].startswith("build ") and buildings[d["a"]] == "b_settlement" and int(d["b"]) > 0:
                starts.setdefault(d["b"], ms)
            if e[5].startswith("delete ") and d["n"] == "1":
                # The loss event can precede the receipt within this update.
                deleted.add((ms, d["first"]))
        elif e[4] == "deposit" and worker_orders.MINERALS.get(d["res"]) == "gold":
            values["gold_delivered"] += int(d["amount"])
            if d["store"] in starts and int(d["amount"]) > 0:
                stores[d["store"]] += int(d["amount"])
        elif e[4] == "next.print" and e[5].startswith("classic_lua storage.gold "):
            values["searches"] += 1
            values["failed_tile_chosen"] += int(d["failed"])
            values["no_site"] += d["site"] == "-1,-1"
    for ms, d in lost:
        if int(d["last_owner"]) == 3 - seat:
            values["enemy"] += 1
            continue
        values["other"] += 1
        values["one_hp"] += d["built"] == "0" and d["hp"] == "1"
        values["deleted"] += (ms, d["id"]) in deleted
        if d["id"] in starts:
            age = ms - starts[d["id"]]
            if age < 0:
                raise ValueError("construction after loss")
            values["matched"] += 1
            values["under_second"] += age < 1000
        sites[d["x"], d["y"]] += 1
    tile, count = sites.most_common(1)[0] if sites else ((), 0)
    keys = ("enemy", "other", "one_hp", "deleted", "matched", "under_second", "gold_delivered",
            "searches", "failed_tile_chosen", "no_site")
    return dict(starts=len(starts), **{k: values[k] for k in keys}, repeats=sum(sites.values()) - len(sites),
                worst_tile=",".join(tile), worst_count=count, new_stores=len(stores), new_gold=sum(stores.values()))


def read(folder, seat, end):
    return measure(game_log.path_lines(folder / "game.log"), seat, end)


def paired(scores):
    for pair in granary_pairs.score_pairs(scores):
        for row, log in pair:
            seat, end = int(row["seat"]), int(row["last_sample_ms"])
            data = read(log.parent, seat, end)
            if data["gold_delivered"] != int(row["deposited_gold"]):
                raise ValueError(f"gold totals disagree for {log}")
            yield dict(seed=row["seed"], seat=seat, policy=row["policy"], through_ms=end, **data)


def searches(lines, seat):
    for line in lines:
        e = worker_orders.EVENT.match(line)
        if e and int(e[2]) == seat and e[4] == "next.print" and e[5].startswith("classic_lua storage.gold "):
            yield int(e[1]), game_log.kv(e[5])


def changed(before, after):
    for (ms, x), (time, y) in zip(before, after, strict=True):
        if x == y and ms == time:
            continue
        if (ms != time or x["failed"] != "1" or y["failed"] != "0" or x["site"] == y["site"]
                or {**x, "site": y["site"], "failed": "0"} != y):
            raise ValueError(f"first difference was not a retry at {ms}")
        return dict(search_ms=ms, resource=x["id"], patch=x["from"], old=x["site"], new=y["site"])
    return dict.fromkeys(("search_ms", "resource", "patch", "old", "new"))


def check_trace(before, plain, seat):
    """A different proposed tile may never be ordered. Preserve every ordinary event."""
    def ordinary():
        for line in before:
            if " storage.gold " in line:
                e = worker_orders.EVENT.match(line)
                if e and int(e[2]) == seat and e[4] == "next.print" and e[5].startswith("classic_lua storage.gold "):
                    continue
            yield line

    for a, b in zip_longest(ordinary(), plain):
        if a != b:
            raise ValueError(f"gameplay changed outside storage reports: {a!r} vs {b!r}")


def audit(watch, trace, trial):
    (case, _), _ = arrivals.matched(watch, trial, observer="watch", label="trial")
    (ref, _), _ = arrivals.matched(watch, trace, observer="watch", label="trace")
    if ref != case:
        raise ValueError("tracing changed the comparison window")
    seat = case["seat"]
    for other in (trace, trial):
        for player in (seat, 3 - seat):
            granary_pairs.check_modules(*(territory_rows.modules(f, player) for f in (watch, other)),
                                        ["econ.lua"] if player == seat else [])
    if (trace / "ticks").read_bytes() != (trial / "ticks").read_bytes():
        raise ValueError(f"tracing changed the retry game on {case['seed']}")
    data = changed(*(searches(game_log.path_lines(f / "game.log"), seat) for f in (watch, trace)))
    check_trace(game_log.path_lines(trace / "game.log"), game_log.path_lines(trial / "game.log"), seat)
    if (watch / "ticks").read_bytes() == (trial / "ticks").read_bytes():
        check_trace(game_log.path_lines(watch / "game.log"), game_log.path_lines(trial / "game.log"), seat)
        tick = None
    else:
        tick, _ = granary_pairs.first_change(watch, trial)
    if tick and (data["search_ms"] is None or tick < data["search_ms"]):
        raise ValueError("game changed before the storage choice")
    # A queued request can sit unpaid for several seconds.
    return dict(seed=case["seed"], seat=seat, **data, changed_ms=tick)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--scores", action="append", nargs=3, type=Path, metavar=("CSV", "CONTROL", "TRIAL"))
    mode.add_argument("--trial", action="append", nargs=2, metavar=("LABEL", "FOLDER"))
    mode.add_argument("--audit", action="append", nargs=3, type=Path, metavar=("WATCH", "TRACE", "TRIAL"))
    args = parser.parse_args()
    if args.scores:
        rows = list(paired(args.scores))
    elif args.trial:
        rows = list(crew_losses.rows(args.trial, True, reader=read))
    else:
        rows = [audit(*case) for case in args.audit]
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
