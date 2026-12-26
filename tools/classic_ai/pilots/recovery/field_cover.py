"""Compare the same staffed granary in both games after the first change of tower site."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import assault_draws
from copper_counterfire import play


def tower_order(lines, seat, at):
    """A site proposal only counts if the game accepted its construction."""
    plan, order, started = None, None, False
    builders, crew = 0, None
    for line in lines:
        if not line.startswith(f"EE-AI {at} p{seat} next "):
            continue
        event = play.pressure.EVENT.match(line)
        if not event:
            continue
        kind, body = event[4], event[5]
        if kind == "next.print" and body.startswith("classic_lua tower.fields "):
            if plan:
                raise ValueError("ambiguous tower proposal")
            plan = play.KV(body)
        elif plan and not started and kind == "next.cmd" and body.startswith("build "):
            d = play.KV(body)
            builders = int(d["n"])
            if order or d["result"] != "ok" or not 1 <= builders <= 3 or int(d["b"]) <= 0:
                raise ValueError("expected a single accepted build")
            order, first = d["b"], d.get("first")
        elif plan and kind == "next.print" and body.startswith("classic_lua tower.crew "):
            d = play.KV(body)
            if not order or started or crew or d["id"] != order or int(d["n"]) != builders:
                raise ValueError("unmatched tower crew")
            crew = d["builders"].split(",")
            if (builders < 2 or len(crew) != builders or len(set(crew)) != builders
                    or crew[0] != first or any(int(i) < 1 for i in crew)):
                raise ValueError("invalid tower crew")
        elif order and kind == "next.print" and body.startswith("classic_lua build.start b_guard_tower_"):
            started = True
    if not started or not 3 <= int(plan["covered"]) <= int(plan["workers"]) or int(plan["workers"]) < 4:
        raise ValueError("missing paid tower for a staffed granary")
    if builders > 1 and (not crew or builders > int(plan["workers"]) - 3):
        raise ValueError("missing or oversized tower crew")
    return dict(granary=plan["granary"], center=plan["at"], site=plan["site"], tower=order,
                workers=int(plan["workers"]), covered=int(plan["covered"]), builders=builders)


def measure(lines, seat, start, stop, granary, center, tower=None):
    """Count credited food at one store and actual local contacts, including the first tick."""
    if not 0 < start < stop or seat not in (1, 2):
        raise ValueError("invalid measurement window")
    x, y = map(int, center.split(","))
    counts = Counter()
    dead = set()
    loss = None
    for line in lines:
        if not any(tag in line for tag in (" deposit ", " combat hit ", " building.lost ", " next.death ")):
            continue
        event = play.pressure.EVENT.match(line)
        if not event or not start <= int(event[1]) < stop:
            continue
        p, kind = int(event[2]), event[4]
        d = play.KV(event[5])
        if kind == "deposit":
            if p == seat and d["res"] == "2" and d["store"] == granary and int(d["amount"]) > 0:
                if loss is not None:
                    raise ValueError("deposit after loss of the granary")
                counts["food"] += int(d["amount"])
            continue
        if kind == "hit":
            if p == seat and d["source"] == tower and int(d["owner"]) == 3 - seat:
                counts["tower_hits"] += 1
            if p != 3 - seat or int(d["owner"]) != seat:
                continue
        elif p != seat or kind not in ("next.death", "building.lost"):
            continue
        if kind == "building.lost" and d["id"] == granary:
            if d["unit"] != "b_granary" or d["x"] + "," + d["y"] != center or loss is not None:
                raise ValueError("granary mismatch")
            loss = int(event[1])
        if (int(d["x"]) - x)**2 + (int(d["y"]) - y)**2 > 36:
            continue
        if kind == "hit":
            counts["received"] += 1
        elif (kind == "building.lost" and d["unit"] in ("b_farm", "b_robotic_farm") and d["built"] == "1"
              and int(d["last_owner"]) == 3 - seat):
            counts["fields_lost"] += 1
        elif (kind == "next.death" and d["unit"] == "citizen" and d["killer"].startswith(f"{3-seat}:")
              and d["id"] not in dead):
            dead.add(d["id"])
    return dict(food=counts["food"], incoming_hits=counts["received"], citizens=len(dead),
                fields_lost=counts["fields_lost"], granary_lost_ms=loss,
                original_tower_hits=counts["tower_hits"] if tower else None)


def shared_end(pair, start):
    """Use the last sample shared by the two games if one finished early."""
    end = int(pair[0]["sample_ms"])
    if end != int(pair[1]["sample_ms"]) or not start < end <= min(int(g["end_ms"]) for g in pair):
        raise ValueError("invalid shared end")
    return end


def compare(roots, rows, horizons, *, outcomes=False):
    for key, pair in assault_draws.decisions(rows):
        seed, seat, at, count = key
        logs = [assault_draws.draw_lines(roots, key, row) for row in pair]
        plan = tower_order(logs[1], seat, at)
        end = shared_end(pair, at)
        for seconds in horizons:
            stop = min(end, at + seconds * 1000)
            output = dict(seed=seed, seat=seat, order_ms=at, count=count, draws=pair[0]["draws"],
                          baseline=pair[0]["policy"], trial=pair[1]["policy"], **plan,
                          seconds=seconds, observed_ms=stop-at)
            for prefix, lines in zip(("base", "trial"), logs, strict=True):
                result = measure(lines, seat, at, stop, plan["granary"], plan["center"],
                                 plan["tower"] if prefix == "trial" else None)
                output.update({prefix + "_" + k: v for k, v in result.items() if v is not None or k != "original_tower_hits"})
            if outcomes:
                output["sample_ms"] = end
                for prefix, row in zip(("base", "trial"), pair, strict=True):
                    for k in ("result", "workers", "army", "land_combat_deaths", "enemy_land_combat_deaths",
                              "military_exchange", "deposited", "deposit_net_advantage"):
                        output[prefix + "_" + k] = row[k]
            yield output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path)
    parser.add_argument("roots", nargs=2, type=Path)
    parser.add_argument("--outcomes", action="store_true", help="append the paired town sample to the 30-minute results")
    args = parser.parse_args()
    with args.games.open() as f:
        horizons = (1800,) if args.outcomes else (300, 900, 1800)
        rows = list(compare(args.roots, list(csv.DictReader(f)), horizons, outcomes=args.outcomes))
    writer = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
