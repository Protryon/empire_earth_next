"""Audit naval responses and first deliveries by fishing boats under fire."""
import argparse
from collections import defaultdict
import csv
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import fisheries
import game_log
import granary_pairs
import local_bank
import recovery
import sim_oracle
import timber_windows
import worker_orders


def distance2(a, b):
    x, y = map(int, a.split(","))
    u, v = map(int, b.split(","))
    return (x - u)**2 + (y - v)**2


def check_shot(d):
    """A ship closing directly must enter tower range before it can fire again."""
    x, y = map(int, d["to"].split(","))
    ax, ay = map(int, d["pos"].split(","))
    cx, cy = map(int, d["center"].split(","))
    if 100 * math.dist((x, y), tuple(map(int, d["from"].split(",")))) > 30 * int(d["speed"]):
        raise ValueError("shelter too far away")
    fraction = int(d["shot"]) / (100 * math.hypot(ax - x, ay - y))
    sx, sy = x + fraction * (ax - x), y + fraction * (ay - y)
    if not 0 <= fraction < 1 or 100 * math.hypot(sx - cx, sy - cy) > int(d["range"]) + 1e-7:
        raise ValueError("uncovered firing position")


def observations(lines, seat, end, *, observer=False, require_advantage=False):
    """Join a decision to the reported hit and, for a withdrawal, a single-boat move receipt."""
    attacks, choices, losses, food = {}, [], {}, defaultdict(list)
    calls = empty = selected = 0
    pauses = []
    receipt = None
    pending = {}
    destinations = arrived = released = held = 0
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[1]) > end:
            continue
        t, player, verb = int(event[1]), int(event[2]), event[4]
        body = event[5].partition(" | ")[0]
        if player != seat:
            if event[3] == "combat" and verb == "hit":
                d = game_log.kv(body)
                if int(d["owner"]) == seat:
                    attacks[int(d["victim"]), int(d["source"])] = t
            continue
        last, receipt = receipt, None
        if verb == "navalflee" and body.startswith("boats "):
            n = int(game_log.kv(body)["units"])
            calls += 1
            empty += n == 0
            selected += n
        elif verb == "next.cmd" and body.startswith("move "):
            d = game_log.kv(body)
            if d["result"] == "ok" and d["n"] == "1":
                receipt = t, int(d["first"]), d["a"] + "," + d["b"]
        elif verb == "next.print" and body.startswith(("classic_lua sea.exposed ", "classic_lua sea.withdraw ")):
            if body.startswith("classic_lua sea.exposed ") != observer:
                raise ValueError(f"wrong naval trace at {t}")
            d = game_log.kv(body)
            boat, attacker = int(d["boat"]), int(d["attacker"])
            hit = attacks.get((boat, attacker))
            if hit is None or not 0 <= t - hit < 1000:
                raise ValueError(f"missing attack at {t}")
            if not observer and last != (t, boat, d["to"]):
                raise ValueError(f"unmatched move receipt at {t}")
            if (int(d["clear"]) != distance2(d["to"], d["pos"]) or int(d["d"]) != distance2(d["from"], d["pos"])
                    or int(d["clear"]) <= int(d["d"]) or d["from"] == d["to"]):
                raise ValueError(f"invalid retreat at {t}")
            if require_advantage and ("tower" not in d or "shot" not in d or int(d["range"]) <= int(d["shot"])):
                raise ValueError(f"no tower with superior range at {t}")
            if "tower" in d:
                distance = distance2(d["to"], d["center"])
                if int(d["sea"]) <= 0 or int(d["range"]) <= 0 or distance * 10_000 > int(d["range"])**2:
                    raise ValueError(f"destination outside tower range at {t}")
                if "shot" in d:
                    check_shot(d)
                destinations += 1
                if not observer:
                    if boat in pending:
                        raise ValueError(f"repeat withdrawal before release at {t}")
                    pending[boat] = d["tower"], t
            choices.append((t, boat, hit, attacker, d["from"], d["to"], d.get("tower")))
        elif verb == "next.print" and body.startswith("classic_lua sea.arrival "):
            d = game_log.kv(body)
            tower, started = pending.pop(int(d["boat"]), (None, None))
            if tower != d["tower"] or d["under"] not in ("0", "1"):
                raise ValueError(f"unmatched return to work at {t}")
            if require_advantage or "reason" in d:
                radius = int(d["range"])
                under = radius > 0 and distance2(d["pos"], d["center"]) * 10_000 <= radius**2
                reason = "covered" if under else "tower_lost" if radius == 0 else "timeout"
                if ((d["under"] == "1") != under or d["reason"] != reason or radius < 0
                        or (reason == "timeout" and t - started < 45_000)):
                    raise ValueError(f"invalid release from tower {tower} at {t}")
            released += 1
            arrived += d["under"] == "1"
        elif verb == "next.print" and body.startswith("classic_lua sea.hold "):
            if int(game_log.kv(body)["boat"]) not in pending:
                raise ValueError(f"unmatched hold at {t}")
            held += 1
        elif verb == "next.print" and body.startswith("classic_lua sea.pause "):
            d = game_log.kv(body)
            first, second = int(d["last"]), int(d["boat"])
            if first == second or int(d["until_ms"]) <= t:
                raise ValueError(f"invalid pair of sinkings at {t}")
            pauses.append((t, first, second))
        elif verb == "next.death" and body.startswith("unit=boat "):
            d = game_log.kv(body)
            if not game_log.off_map_citizen(body):
                losses[int(d["id"])] = t
        elif verb == "deposit":
            d = game_log.kv(body)
            if d["res"] == "2" and d["cls"] in local_bank.fishing_classes() and int(d["amount"]) > 0:
                food[int(d["unit"])].append((t, int(d["amount"])))

    for t, first, second in pauses:
        # A death and its Lua response can be logged in either order.
        if first not in losses or second not in losses or abs(t - losses[second]) >= 1000:
            raise ValueError(f"missing sinking at {t}")
        if not 0 <= losses[second] - losses[first] < 61000:
            raise ValueError(f"unrelated sinkings at {t}")
    result = dict(pauses=len(pauses), first_pause_ms=pauses[0][0] if pauses else None,
                  naval_calls=calls, empty=empty, selected=selected, choices=len(choices),
                  boats=len({c[1] for c in choices}), tower_destinations=destinations, held=held,
                  released=released, released_under_tower=arrived, first_ms=None, first_id=None, first_delay_ms=None,
                  first_lost_5m=None, first_paid_5m=None, max_delay_ms=None)
    if choices:
        start, vessel, hit, *_ = choices[0]
        result.update(first_ms=start, first_id=vessel, first_delay_ms=start-hit,
                      max_delay_ms=max(t-contact for t, _, contact, *_ in choices))
        if start + 300_000 <= end:
            result["first_lost_5m"] = int(start < losses.get(vessel, 0) <= start + 300_000)
            result["first_paid_5m"] = sum(a for t, a in food[vessel] if start < t <= start + 300_000)
    for minutes in (1, 5):
        span = minutes * 60_000
        windows = {}
        for t, boat, *_ in choices:
            if t + span <= end:
                windows.setdefault(boat, t)
        payments = [sum(a for t, a in food[boat] if start < t <= start + span) for boat, start in windows.items()]
        result.update({f"observed_{minutes}m": len(windows),
                       f"lost_{minutes}m": sum(t < losses.get(b, 0) <= t + span for b, t in windows.items()),
                       f"delivered_{minutes}m": sum(n > 0 for n in payments), f"food_{minutes}m": sum(payments)})
    return result, choices


def pair(watch, trial, label):
    old, seed, first, end = arrivals.source(watch)
    new, n, start, stop = arrivals.source(trial)
    if (seed, first, end) != (n, start, stop) or any(old[k] != new[k] for k in (
            "source", "checkpoint", "seconds", "candidate_seat")):
        raise ValueError(f"different comparison on {seed}")
    count = timber_windows.matches(Path(old["source"]), watch)
    traces = [sim_oracle.tick_lines(d / "ticks") for d in (watch, trial)]
    if any(len(t) != count or sim_oracle.tick_gap(d / "ticks", t)
           for d, t in zip((watch, trial), traces, strict=True)):
        raise ValueError(f"unequal traces on {seed}")
    diff = sim_oracle.first_tick_difference(*traces)
    tick = int(traces[1][diff[0]][1]["ms"]) if diff else None
    seat = old["candidate_seat"]
    initial = None
    for i, folder in enumerate((watch, trial)):
        result, choices = observations(game_log.path_lines(folder / "game.log"), seat, end, observer=i == 0)
        if i == 0:
            initial = next(iter(choices), None)
        else:
            pause = result["first_pause_ms"]
            if pause and (not initial or pause <= initial[0]):
                # A production pause can precede the first possible move.
                # It affects ticks only when a replacement would have trained.
                if (tick and tick < pause) or (choices and choices[0][0] < pause):
                    raise ValueError(f"change before the first pause on {seed}")
            elif (initial != next(iter(choices), None) or bool(tick) != bool(initial)
                  or (tick and not 0 <= tick - initial[0] < 1000)):
                raise ValueError(f"first naval move and divergence disagree on {seed}")
        yield dict(seed=seed, seat=seat, policy=label if i else "control", first_sample_ms=first,
                   last_sample_ms=end, ticks=count, changed_ms=tick, **result)


def losses_from_start(lines, seat, end):
    """Count a boat's whole fishing history through the paired sample, starting at game launch."""
    boats, _, classes = fisheries.ship_classes()
    first_order, food, after = {}, defaultdict(int), defaultdict(int)
    losses = []
    unpaid = rapid = repeated = orders = 0
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[1]) > end or int(event[2]) != seat:
            continue
        t, verb = int(event[1]), event[4]
        body = event[5].partition(" | ")[0]
        if verb == "deposit":
            d = game_log.kv(body)
            if d["res"] == "2" and d["cls"] in local_bank.fishing_classes():
                food[d["unit"]] += int(d["amount"])
        elif verb == "next.cmd" and body.startswith("gather "):
            d = game_log.kv(body)
            if d["result"] == "ok" and d["n"] == "1":
                first_order.setdefault(d["first"], t)
        elif verb == "next.cmd" and body.startswith("train "):
            order = recovery.accepted_train(line, seat)
            if order and classes.get(order[1]) in boats:
                orders += order[2]
                if losses and t > losses[0][0]:
                    after[game_log.kv(body)["first"]] += order[2]
        elif verb == "next.death" and body.startswith("unit=boat ") and not game_log.off_map_citizen(line):
            d = game_log.kv(body)
            boat, x, y = d["id"], int(d["x"]), int(d["y"])
            unpaid += food[boat] == 0
            rapid += boat in first_order and 0 <= t - first_order[boat] <= 30_000
            repeated += any(0 <= t - ms <= 120_000 and (x-a)**2 + (y-b)**2 <= 64 for ms, a, b in losses)
            losses.append((t, x, y))
    return dict(lost_boats=len(losses), boats_ordered=orders, fishing_food=sum(food.values()),
                lost_without_delivery=unpaid, lost_30s_from_first_gather=rapid,
                lost_near_previous_2m=repeated, ordered_after_first_loss=sum(after.values()),
                most_at_one_dock=max(after.values(), default=0))


def duels(inputs):
    """The first accepted move must explain any difference in a full game."""
    for scores in granary_pairs.score_pairs(inputs):
        for i, (row, log) in enumerate(scores):
            fields = {k: row[k] for k in ("seed", "seat", "policy", "first_sample_ms", "last_sample_ms")}
            end = int(row["last_sample_ms"])
            result, choices = observations(game_log.path_lines(log), int(row["seat"]), end, require_advantage=True)
            losses = losses_from_start(game_log.path_lines(log), int(row["seat"]), end)
            if any(losses[k] != int(row[k]) for k in ("lost_boats", "boats_ordered", "fishing_food")):
                raise ValueError(f"fishing accounts disagree on {row['seed']}")
            if result["pauses"] or result["held"] or (not i and choices):
                raise ValueError(f"unexpected naval policy on {row['seed']}")
            tick = int(row["first_changed_tick_ms"] or 0) or None
            if i:
                # The paired sample can end before the last few seconds of play.
                if choices or (tick and tick <= end):
                    granary_pairs.check_change(result["first_ms"], tick, row["seed"])
            yield dict(**fields, changed_ms=tick, **result, **losses)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--pair", action="append", type=Path, nargs=2, metavar=("WATCH", "TRIAL"))
    mode.add_argument("--scores", action="append", type=Path, nargs=3, metavar=("CSV", "CONTROL", "TRIAL"))
    parser.add_argument("--label", default="skiff")
    args = parser.parse_args()
    data = list(duels(args.scores)) if args.scores else [r for a, b in args.pair for r in pair(a, b, args.label)]
    if len({(r["seed"], r["seat"], r["policy"]) for r in data}) != len(data):
        parser.error("duplicate comparison")
    writer = csv.DictWriter(sys.stdout, fieldnames=data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
