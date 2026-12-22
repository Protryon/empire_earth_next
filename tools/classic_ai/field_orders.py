"""Relate farms or specified tiles to worker orders and observed militia danger zones.

The coordinates and build state come from subsequent building losses,
including cleanup at defeat. Check them against the field census. A plot
can be built after the requested time, and surviving plots can be absent.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from worker_orders import EVENT, game_log, order_summary

FIELDS = re.compile(r"EE-GAME (\d+) p(\d+) fields (.*)")
FARMS = {"b_farm", "b_robotic_farm"}


def locations(lines, player, at, sites=()):
    plots = {f"{x},{y}": dict(x=x, y=y) for x, y in sites}
    hits, zones = [], {}
    census = center = None
    focused = False
    for line in lines:
        if match := FIELDS.match(line):
            if int(match[2]) == player and int(match[1]) <= at:
                fields = game_log.kv(match[3])
                census = dict(ms=int(match[1]), **{k: int(fields[k]) for k in ("built", "unfinished", "staffed")})
            continue
        event = EVENT.match(line)
        if not event:
            continue
        t, seat = int(event[1]), int(event[2])
        manager, verb, body = event.group(3, 4, 5)
        if not sites and seat == player and (manager, verb) == ("cp", "building.lost") and t > at:
            f = game_log.kv(body)
            if f.get("unit") in FARMS and all(k in f for k in ("id", "built", "x", "y")):
                plots[int(f["id"])] = dict(x=int(f["x"]), y=int(f["y"]), lost_ms=t,
                                           built_at_loss=int(f["built"]), hp_at_loss=int(f.get("hp", -1)))
        if not at - 30_000 <= t <= at:
            continue
        if seat != player and (manager, verb) == ("combat", "hit"):
            f = game_log.kv(body)
            if f.get("owner") == str(player):
                hits.append((int(f["x"]), int(f["y"])))
        if seat != player or verb != "next.print":
            continue
        # Keep the widest recall when two zones coincide. They all
        # have the same ten-tile exclusion for new gathering orders.
        if body.startswith("classic_lua militia.zone "):
            f = game_log.kv(body)
            x, y = map(int, f["at"].split(","))
            radius = int(f["flee"])
            if radius > zones.get((t, x, y), {}).get("flee", 0):
                zones[t, x, y] = dict(ms=t, x=x, y=y, source=f["source"], flee=radius)
        # Older logs may only have the post-order evacuation message,
        # or the position followed by a retreat decision.
        elif body.startswith("classic_lua militia.evacuate "):
            x, y = map(int, game_log.kv(body)["at"].split(","))
            zones.setdefault((t, x, y), dict(ms=t, x=x, y=y))
        elif body.startswith(("classic_lua militia.screen ", "classic_lua militia.focus ")):
            x, y = map(int, game_log.kv(body)["at"].split(","))
            center = dict(ms=t, x=x, y=y)
            focused = body.startswith("classic_lua militia.focus ")
        elif body.startswith("classic_lua militia run "):
            # A targeted check always has a refuge and nearby workers.
            # It marks the area even if no worker needs to move.
            if center and center["ms"] == t and (focused or int(game_log.kv(body)["citizens"]) > 0):
                zones.setdefault((t, center["x"], center["y"]), center)
            center = None
    for plot in plots.values():
        def near(x, y):
            return (x - plot["x"]) ** 2 + (y - plot["y"]) ** 2 <= 100

        plot["nearby_hits"] = sum(near(x, y) for x, y in hits)
        plot["known_zones"] = [z for z in zones.values() if near(z["x"], z["y"])]
    return plots, census


def field_report(path, player, at):
    plots, census = locations(game_log.path_lines(path), player, at)
    if not plots:
        raise ValueError("no farm coordinates in later loss records")
    report = order_summary(game_log.path_lines(path), player, targets=plots)
    for patch, row in plots.items():
        trips = [t for t in report["target_trips"] if t["patch"] == patch]
        row["gather_orders_at_ms"] = [t["worker"] for t in trips if t["start"] <= at and
                                      (at < t["end"] or at == t["end"] and t["reason"] == "cutoff")]
        jobs = [t for t in report["target_repairs"] if t["patch"] == patch and t["build_start"] in FARMS]
        row["queue_orders_all_game"] = len(jobs)
        row["builders"] = len({t["worker"] for t in jobs})
        row["after_order"] = dict(Counter(t["reason"] for t in jobs))
    return dict(player=player, ms=at, census=census, later_losses=plots,
                unidentified_groups=report["unidentified_groups"])


def assignment_report(path, player, *, classic_targets=False, through_ms=None):
    """Find switches and queue retries, optionally through a paired game cutoff."""

    def lines():
        for line in game_log.path_lines(path):
            if through_ms is not None:
                match = EVENT.match(line)
                if not match or int(match[1]) > through_ms:
                    continue
            yield line

    fields, candidates, own = set(), set(), set()
    observed = False
    for line in lines():
        event = EVENT.match(line)
        if not event or int(event[2]) != player:
            continue
        observed = True
        manager, verb, body = event.group(3, 4, 5)
        if (manager, verb) == ("cp", "building.lost"):
            f = game_log.kv(body)
            if f.get("unit") in FARMS and "id" in f:
                fields.add(int(f["id"]))
        elif verb == "next.print" and body.startswith("classic_lua food.return "):
            fields.add(int(game_log.kv(body)["id"]))
        elif (manager, verb) == ("next", "next.cmd") and body.startswith("repair "):
            candidates.add(int(game_log.kv(body)["a"]))
        elif classic_targets and (manager, verb) == ("next", "next.cmd") and body.startswith("gather "):
            # In stock Classic a farm is the only gather target the seat
            # creates. The rest come from Gaia via ai.resources. SavedUnitId
            # encodes the creating player in its top byte.
            order = game_log.kv(body)
            if order.get("result") == "ok" and player > 0 and (int(order["a"]) >> 24) == player:
                own.add(int(order["a"]))
    targets = fields | candidates | own
    if not targets and not (observed and classic_targets):
        raise ValueError("no farm locations or repair orders in log")
    orders = order_summary(lines(), player, targets=targets) if targets else {}
    queue = Counter(t["patch"] for t in orders.get("target_repairs", ()) if t["build_start"] in FARMS)
    fields.update(queue)
    inferred = len(own - fields)
    fields.update(own)
    trips = [t for t in orders.get("target_trips", ()) if t["patch"] in fields]
    switches = []
    for trip in trips:
        new = trip.get("after_stop")
        if new and new["action"] == "gather" and new["a"] in fields and new["a"] != trip["patch"]:
            switches.append(dict(worker=trip["worker"], start=trip["start"], end=trip["end"],
                                 elapsed_ms=trip["end"] - trip["start"], old=trip["patch"], new=new["a"]))
    report = dict(player=player, known_fields=len(fields), unidentified_groups=orders.get("unidentified_groups", 0),
                  queue_orders=sum(queue.values()), repeated_orders={p: n for p, n in queue.most_common() if n > 1},
                  gathers=len(trips), after_gather=dict(Counter(t["reason"] for t in trips)),
                  switches=switches)
    if classic_targets:
        report["inferred_fields"] = inferred
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--player", type=int, required=True)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--at-ms", type=int, help="time of the demand calculation")
    mode.add_argument("--orders", action="store_true", help="show switches and repeated queue orders across the log")
    parser.add_argument("--classic-targets", action="store_true",
                        help="with --orders, infer surviving farms from the stock Classic seat's own gather targets")
    parser.add_argument("--through-ms", type=int, help="with --orders, include events up to this timestamp")
    parser.add_argument("--site", type=int, nargs=2, action="append", metavar=("X", "Y"),
                        help="check an explicit tile at --at-ms, repeat for additional locations")
    args = parser.parse_args()
    if not args.orders and (args.classic_targets or args.through_ms is not None):
        parser.error("--classic-targets and --through-ms require --orders")
    if args.site:
        if args.at_ms is None:
            parser.error("--site requires --at-ms")
        sites, _ = locations(game_log.path_lines(args.log), args.player, args.at_ms, args.site)
        result = dict(player=args.player, ms=args.at_ms, sites=sites)
    elif args.orders:
        result = assignment_report(args.log, args.player, classic_targets=args.classic_targets, through_ms=args.through_ms)
    else:
        result = field_report(args.log, args.player, args.at_ms)
    print(json.dumps(result, indent=2))
