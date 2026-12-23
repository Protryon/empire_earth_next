"""Where Classic land soldiers fought relative to their last observed duty and home."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import granary_pairs
import window_pairs
import worker_orders


def observe(lines, seat, end):
    tracked, visits, first = {}, Counter(), {}
    counts, losses, dead = Counter(), [], set()
    for line in lines:
        if all(phrase not in line for phrase in (" post.soldier ", " unit.death ", " combat hit ")):
            continue
        m = worker_orders.EVENT.match(line)
        if not m or int(m[2]) != seat or int(m[1]) > end:
            continue
        time, verb, body = int(m[1]), m[4], m[5]
        d = game_log.kv(body)
        if verb == "next.print" and body.startswith("classic_lua post.soldier "):
            uid = int(d["id"])
            if uid in dead or (uid in tracked and time <= tracked[uid][0]):
                raise ValueError(f"unexpected update for soldier {uid} at {time}")
            if min(int(d[k]) for k in ("hp", "radius")) <= 0 or d["militia"] not in ("0", "1"):
                raise ValueError(f"bad post at {time}")
            if uid not in first:
                if d["first"] not in ("0", "1"):
                    raise ValueError(f"missing first observation of {uid}")
                first[uid] = time, int(d["first"])
            tracked[uid] = time, d
            counts["observations"] += 1
        elif verb == "hit" and int(d["owner"]) == 3 - seat:
            if int(d["source"]) in tracked:
                visits[int(d["source"])] += 1
        elif (verb == "unit.death" and int(d["killer"].split(":")[0]) == 3 - seat
              and d["unit"] != "pathpoint" and int(d["d"]) >= 0):
            uid = int(d["id"])
            if uid in dead:
                raise ValueError(f"duplicate death {uid}")
            dead.add(uid)
            counts["combat"] += 1
            if uid not in tracked:
                continue
            seen, post = tracked[uid]
            if time - seen > 35000 or post["class"] != d["unit"]:
                counts["stale"] += 1
                continue
            origin, new = first[uid]
            duty = "militia" if post["militia"] == "1" else post["task"]
            beyond = int(d["d"]) > int(post["radius"])
            counts["linked"] += 1
            counts["new_ids"] += new
            who = d["killer"].split(":")
            if duty == "defend":
                counts["defend"] += 1
                counts["defend_near"] += int(d["d"]) <= 12
                counts["defend_beyond"] += beyond
                if beyond:
                    counts["pool"] += post["role"] == "pool"
                    counts["attacking"] += d["goal"] == "attack"
                    counts["tower"] += who[1].startswith("b_guard_tower_")
                    counts["victim_of_citizen"] += who[-1] == "c"
                    counts["no_hits"] += not visits[uid]
                    counts["new_beyond"] += new
                    counts["early_beyond"] += bool(new) and time - origin <= 120000
                    counts["beyond_35"] += int(d["d"]) > 35
            elif duty == "militia":
                counts["militia"] += 1
                counts["militia_beyond"] += beyond
            elif duty in ("attack", "push", "raid", "retreat"):
                counts[duty] += 1
            losses.append(dict(ms=time, id=uid, unit=d["unit"], first_ms=origin, new=new, sample_ms=seen,
                               duty=duty, group=post["group"], role=post["role"], radius=post["radius"],
                               d=d["d"], outside=int(beyond), goal=d["goal"], killed_by=who[1], hits=visits[uid]))
    if not tracked:
        raise ValueError("no post observations")
    totals = dict(ids=len(tracked))
    for key in ("observations", "combat", "linked", "stale", "new_ids", "defend", "defend_near",
                "defend_beyond", "pool", "attacking", "victim_of_citizen", "no_hits", "new_beyond",
                "early_beyond", "beyond_35", "militia", "militia_beyond", "tower",
                "attack", "push", "raid", "retreat"):
        totals[key] = counts[key]
    return totals, losses


def compare(before, after, original):
    """Both observers must match separate, independent replays through the last tick."""
    seed, seat = window_pairs.check(before, after, ["units.lua"])
    window_pairs.check(original, after, ["army.lua"])
    for case, folder in arrivals.matched(before, after, observer="control", label="payready"):
        if (folder is after and (after / "ticks").read_bytes() != (original / "ticks").read_bytes()):
            raise ValueError(f"watching payready changed the game on {seed}")
        summary, deaths = observe(game_log.path_lines(folder / "game.log"), seat, case["end_ms"])
        yield case | summary, [case | row for row in deaths]


def opening(before, after, baseline, trial, prices):
    """Verify both observers against uninterrupted games from Prehistoric."""
    cfg = json.loads((trial / "config.json").read_text())
    seed, = cfg["seeds"]
    seat = cfg.get("candidate_seat", 1)
    bank = granary_pairs.bank
    scores = bank.paired_folders(baseline, trial, seed, prices, candidate_seat=seat)
    granary_pairs.check_modules(granary_pairs.territory.modules(baseline, seat),
                                granary_pairs.territory.modules(trial, seat), ["army.lua", "trial_groups.lua"])
    end = min(int(row["last_sample_ms"]) for row in scores)
    for policy, watch, plain in (("control", before, baseline), ("postcenter", after, trial)):
        bank.paired_folders(plain, watch, seed, prices, candidate_seat=seat)
        granary_pairs.check_modules(granary_pairs.territory.modules(plain, seat),
                                    granary_pairs.territory.modules(watch, seat), ["army.lua"])
        if (watch / "ticks").read_bytes() != (plain / "ticks").read_bytes():
            raise ValueError(f"watching {policy} changed the game on {seed}")
        case = dict(seed=seed, seat=seat, policy=policy, start_ms=0, end_ms=end)
        summary, deaths = observe(game_log.path_lines(watch / "game.log"), seat, end)
        yield case | summary, [case | row for row in deaths]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--pair", nargs=3, action="append", type=Path,
                       metavar=("CONTROL_WATCH", "TRIAL_WATCH", "TRIAL"))
    group.add_argument("--opening", nargs=4, action="append", type=Path,
                       metavar=("CONTROL_WATCH", "TRIAL_WATCH", "CONTROL", "TRIAL"))
    parser.add_argument("--details", type=Path)
    args = parser.parse_args()
    rows, detail = [], []
    prices = granary_pairs.bank.exchange.prices() if args.opening else None
    for pair in args.pair or args.opening:
        compared = opening(*pair, prices) if args.opening else compare(*pair)
        for row, records in compared:
            rows.append(row)
            detail.extend(records)
    if args.details:
        with args.details.open("x", newline="") as stream:
            window_pairs.write(stream, detail)
    window_pairs.write(sys.stdout, rows)
