"""Follow the same outnumbered workers after the first changed withdrawal in a full game."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrival_paths
import game_log
import granary_pairs
import metal_crews
import retreat_audit
import worker_orders


def redirects(lines, seat, end):
    for ms, verb, body in metal_crews.events(lines, seat, end):
        if verb == "next.print" and body.startswith("classic_lua militia.away "):
            d = game_log.kv(body)
            if 5 <= int(d["n"]) < 20:
                if d["from"] == d["to"]:
                    raise ValueError(f"unchanged destination at {ms}")
                yield ms, d


def roster(lines, seat, ms, size, destination, *, outnumbered=True):
    """Read the specific militia order, including every accepted worker ID."""
    parts = []
    announced = False
    for t, verb, body in metal_crews.events(lines, seat, ms):
        if t != ms:
            continue
        d = game_log.kv(body)
        if not announced:
            if verb == "next.print" and body.startswith("classic_lua militia run "):
                if int(d["citizens"]) != size or (outnumbered and
                         (int(d["soldiers"]) > 1 or int(d["raiders"]) <= size)):
                    raise ValueError(f"wrong withdrawal at {ms}")
                announced = True
            continue
        if verb == "next.members" and body.startswith("move "):
            parts.append((t, "move", d["ids"], tuple(map(int, d["units"].split(",")))))
        elif verb == "next.cmd" and body.startswith("move "):
            if size == 1:
                crew = [int(d["first"])]
                if (parts or d["result"] != "ok" or d["n"] != "1"
                        or d["ids"] != retreat_audit.fingerprint(crew)):
                    raise ValueError(f"unconfirmed solo move at {ms}")
            else:
                crew = worker_orders.selection(parts, ms, "move", d)
            if len(crew) != size or destination != f'{d["a"]},{d["b"]}':
                raise ValueError(f"wrong destination or group size at {ms}")
            return crew
        else:
            break
    raise ValueError(f"missing withdrawal at {ms}")


def follow(lines, seat, start, until, crew):
    """Count only losses and positive deposits after the original order."""
    lost, paid = {}, set()
    deposit = 0
    for ms, verb, body in metal_crews.events(lines, seat, until):
        if ms <= start:
            continue
        if verb == "next.death" and body.startswith("unit=citizen "):
            unit = int(game_log.kv(body)["id"])
            if unit in crew:
                if unit in lost:
                    raise ValueError(f"duplicate death of {unit}")
                lost[unit] = ms
        elif verb == "deposit":
            d = game_log.kv(body)
            unit = int(d["unit"])
            if unit in crew and int(d["amount"]) > 0:
                if unit in lost:
                    raise ValueError(f"delivery after death of {unit}")
                paid.add(unit)
                deposit += int(d["amount"])
    minute = sum(ms <= start + 60_000 for ms in lost.values()) if until >= start + 60_000 else None
    return dict(first_minute_lost=minute, group_lost=len(lost), group_paid=len(paid), group_deposit=deposit)


def rows(inputs):
    for pair in granary_pairs.score_pairs(inputs):
        trial, new = pair[1]
        seed, seat, end = trial["seed"], int(trial["seat"]), int(trial["last_sample_ms"])
        changes = list(redirects(game_log.path_lines(new), seat, end))
        start = changes[0][0] if changes else None
        granary_pairs.check_change(start, trial["first_changed_tick_ms"], seed)
        original = None
        for (row, log), key in zip(pair, ("from", "to"), strict=True):
            losses = arrival_paths.before_delivery(game_log.path_lines(log), row)
            stats = dict(first_ms=start, workers=None, destination=None, follow_ms=None, first_minute_lost=None,
                         group_lost=None, group_paid=None, group_deposit=None)
            if changes:
                first = changes[0][1]
                goal = first[key]
                crew = roster(game_log.path_lines(log), seat, start, int(first["n"]), goal)
                if original is not None and original != crew:
                    raise ValueError(f"the first two groups differ on {seed}")
                original = crew
                stop = min(start + 300_000, end)
                stats.update(workers=len(crew), destination=goal, follow_ms=stop - start,
                             **follow(game_log.path_lines(log), seat, start, stop, set(crew)))
            yield dict(seed=seed, seat=seat, pair=trial["policy"], policy=row["policy"], through_ms=end,
                       redirected=len(changes) if key == "to" else 0, **stats, **losses)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--games", required=True, action="append", type=Path, nargs=3,
                        metavar=("SCORES", "CONTROL", "CANDIDATE"))
    results = list(rows(parser.parse_args().games))
    writer = csv.DictWriter(sys.stdout, fieldnames=results[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(results)
