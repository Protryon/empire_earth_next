"""Track the first eligible guard and subsequent hospital visits in matched continuations."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import granary_pairs
import window_pairs
import worker_orders


def observe(lines, seat, end, moving):
    """An offer in the control has the same monitoring but no move order."""
    last_move, first = None, None
    active, patients, samples = {}, set(), {}
    stats = Counter()
    for line in lines:
        if " clinic." not in line and " next.cmd move " not in line:
            continue
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms, verb, body = int(event[1]), event[4], event[5].partition(" | ")[0]
        if ms > end:
            continue
        if verb == "next.cmd" and body.startswith("move "):
            command = game_log.kv(body)
            last_move = (ms, command["first"], command["a"], command["b"], command["n"], command["result"])
            continue
        if verb != "next.print" or not body.startswith("classic_lua clinic."):
            continue
        op, d = body.split()[1], game_log.kv(body)
        uid = d["id"]
        if op == "clinic.visit":
            if moving and last_move != (ms, uid, d["x"], d["y"], "1", "ok"):
                raise ValueError(f"unconfirmed move for {uid} at {ms}")
            # The early scripts indexed groups by the old ID after
            # an upgrade. Count a restarted visit as unfinished.
            if uid in active:
                stats["restarted"] += 1
            if first is None:
                first = dict(at_ms=ms, **{k: d[k] for k in ("id", "cls", "site", "x", "y", "hp", "max", "d")})
            active[uid] = ms, int(d["hp"])
            patients.add(uid)
            stats["visits"] += 1
        elif op == "clinic.end":
            if uid not in active:
                raise ValueError(f"missing offer for {uid} at {ms}")
            start, health = active.pop(uid)
            reason = d["why"]
            if ms - start != int(d["ms"]) or reason not in ("well", "time", "site", "lost"):
                raise ValueError(f"unmatched outcome for {uid} at {ms}")
            stats[reason] += 1
            stats["near"] += int(d["near"])
            if reason != "lost":
                gain = int(d["hp"]) - health
                if gain != int(d["gain"]):
                    raise ValueError(f"wrong health change for {uid} at {ms}")
                stats["live_gain"] += gain
        elif op == "clinic.sample":
            sec = int(d["sec"])
            elapsed = int(d["elapsed"])
            if (not first or uid != first["id"] or elapsed != ms - first["at_ms"] or elapsed < sec * 1000
                    or sec not in (30, 60, 120) or sec in samples):
                raise ValueError(f"unmatched observation for {uid} at {ms}")
            samples[sec] = d

    summary = {k: stats[k] for k in ("visits", "near", "well", "time", "site", "lost", "live_gain")}
    summary.update(patients=len(patients), pending=len(active), restarted=stats["restarted"])
    summary.update({"first_" + key: first[key] if first else None
                    for key in ("at_ms", "id", "cls", "site", "x", "y", "hp", "max", "d")})
    for sec in (30, 60, 120):
        for key in ("elapsed", "hp", "max", "cls", "d", "doing"):
            summary[key + str(sec)] = samples.get(sec, {}).get(key)
    return summary


def matched(before, after, base=None):
    seed, seat = window_pairs.check(before, after, ["army.lua"])
    config, _, _, until = arrivals.source(before)
    if base:
        window_pairs.check(base, before, ["army.lua"])
    else:
        base = window_pairs.territory_rows.control_folder(config)
    if (base / "ticks").read_bytes() != (before / "ticks").read_bytes():
        raise ValueError(f"monitoring changed the control on {seed}")
    end = min(until, arrivals.source(after)[3])
    rows = []
    for folder in (before, after):
        case = dict(seed=seed, seat=seat, policy=folder.parent.name, start_ms=config["checkpoint"]["at_ms"], end_ms=end)
        data = observe(game_log.path_lines(folder / "game.log"), seat, end, folder == after)
        rows.append(case | data)
    old, new = rows
    if any(old[k] != new[k] for k in old if k.startswith("first_")):
        raise ValueError(f"different first patients on {old['seed']}")
    return rows


def games(pairs):
    """Count actual visits in both policies to each pair's common cutoff."""
    for pair in pairs:
        for row, log in pair:
            seat, end = int(row["seat"]), int(row["last_sample_ms"])
            case = dict(seed=row["seed"], seat=seat, policy=row["policy"], start_ms=0, end_ms=end)
            yield case | observe(game_log.path_lines(log), seat, end, True)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument("--pair", action="append", nargs=2, type=Path, metavar=("WATCH", "CHANGE"))
    mode.add_argument("--scores", action="append", nargs=3, type=Path, metavar=("SCORES", "CONTROL", "TRIAL"))
    cli.add_argument("--base", type=Path, help="parent of alternate plain control trials by seed")
    args = cli.parse_args()
    if args.scores:
        if args.base:
            cli.error("--base is only used with --pair")
        rows = list(games(granary_pairs.score_pairs(args.scores)))
    else:
        rows = [row for watch, change in args.pair for row in matched(
            watch, change, args.base / watch.name if args.base else None)]
    writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
