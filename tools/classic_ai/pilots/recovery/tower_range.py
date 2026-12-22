"""Check Classic's first tower purchase, actual range and combat on matched starts."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import granary_pairs
import game_log
import worker_orders


def read(lines, seat, end, *, candidate, verify_spending=False):
    """Check a Prehistoric start with enough stone at the first completed tower."""
    order = completed = first = cost = paid = original = None
    recorded = None
    stats = {}
    towers = kills = civilian = boats = long_range = 0
    killer = f"killer={seat}:b_guard_tower_"
    for line in lines:
        if "guard_tower_" not in line and not (order and recorded is None and " cp spend " in line):
            continue
        event = worker_orders.EVENT.match(line)
        if not event or int(event[1]) > end:
            continue
        ms, player, verb = int(event[1]), int(event[2]), event[4]
        body, _, stock = event[5].partition(" | ")
        if player == seat and verb == "spend" and order and recorded is None:
            recorded = game_log.five(game_log.kv(body)["improve"])[2]
        if player == 3 - seat and verb in ("unit.death", "next.death") and killer in body:
            d = game_log.kv(body)
            if verb == "unit.death":
                kills += 1
                long_range += int(d["kd"]) >= 5
            elif not game_log.off_map_citizen(body):
                civilian += d["unit"] == "citizen"
                boats += d["unit"] == "boat"
        if player != seat or verb != "next.print":
            continue
        if body.startswith("classic_lua build.start b_guard_tower_"):
            towers += 1
        elif body.startswith("classic_lua tower.stats "):
            d = game_log.kv(body)
            reach = int(d["range"])
            if not candidate or reach <= 0:
                raise ValueError(f"unexpected range sample at {ms}")
            if first is None:
                first, before, original = (ms, d), int(game_log.kv(stock)["s"]), reach
            if order is not None:
                if int(d["level"]) <= int(d["max"]):
                    raise ValueError(f"unpaid class after improvement at {ms}")
                if completed is None and reach > original and d["class"] == first[1]["class"]:
                    completed = ms
            stats[d["class"]] = reach
        elif body.startswith("classic_lua tower.range "):
            d = game_log.kv(body)
            if order is not None or first is None or first[0] != ms or any(
                    first[1][key] != d[key] for key in ("class", "id", "level")):
                raise ValueError(f"unexpected purchase at {ms}")
            order = ms
            food, wood, cost, gold, iron = game_log.five(d["price"])
            paid = before - int(game_log.kv(stock)["s"])
            if food or wood or gold or iron or cost <= 0 or paid <= 0 or abs(cost - paid) > 1:
                raise ValueError(f"unexpected tower debit at {ms}")
    if candidate and (completed is None or not 0 < completed - order < 70_000):
        raise ValueError("expected the first tower to gain range within 70 seconds of payment")
    if candidate and verify_spending and recorded != paid:
        raise ValueError(f"debited {paid} stone but recorded {recorded} in the next spending report")
    ranges = "/".join(f"{k.removeprefix('b_guard_tower_')}={v}" for k, v in stats.items())
    return dict(order_ms=order, stone_quote=cost, stone_debited=paid, stone_reported=recorded,
                increase_seen_ms=completed, range_before=original, ranges=ranges,
                tower_starts=towers, unit_kills=kills, at_least_five_tiles=long_range,
                citizen_kills=civilian, boat_kills=boats)


def compare(inputs, verify_spending):
    for pair in granary_pairs.score_pairs(inputs):
        for i, (position, log) in enumerate(pair):
            fields = {key: position[key] for key in ("seed", "seat", "policy", "last_sample_ms")}
            record = read(game_log.path_lines(log), int(fields["seat"]), int(fields["last_sample_ms"]),
                          candidate=i == 1, verify_spending=verify_spending)
            if i:
                granary_pairs.check_change(record["order_ms"], position["first_changed_tick_ms"], fields["seed"])
            yield dict(**fields, **record)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scores", action="append", nargs=3, type=Path, required=True,
                        metavar=("CSV", "CONTROL", "CANDIDATE"))
    parser.add_argument("--verify-spending", action="store_true",
                        help="require the first payment to appear in the next improvement spending period")
    args = parser.parse_args()
    rows = list(compare(args.scores, args.verify_spending))
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
