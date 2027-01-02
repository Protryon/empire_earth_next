"""Trace Classic's fishing losses, returns to work and accepted ship orders."""
import argparse
import csv
from functools import cache
import json
from pathlib import Path
import re
from statistics import median
import sys

sys.path[:0] = [str(p) for p in Path(__file__).resolve().parents[:2]]
import game_log
import local_bank
import recovery

TRACE = re.compile(r"EE-AI (\d+) p(\d+) (.*)")


@cache
def ship_classes():
    """Order receipts use tech IDs, deaths use object names and deposits use object IDs."""
    tree = local_bank.exchange.TREE
    with tree.with_name("dbobjects.csv").open() as stream:
        objects = list(csv.DictReader(line for line in stream if not line.startswith("#")))
    boats = {r["id"] for r in objects if r["row"] in local_bank.fishing_classes()}
    warships = {r["id"] for r in objects if r["mCategory"] == "4" and r["mIsAttackUnit"] == "1"}
    with tree.open() as stream:
        units = {int(r["mID"]): r["mUnitClass"] for r in csv.DictReader(line for line in stream if not line.startswith("#"))
                 if r["mMakesUnit"] == "1"}
    return boats, warships, units


def summary(lines, seat, end=None, *, start=0):
    """Include events through the sampled cutoff, even for games that finish later."""
    boats, warships, units = ship_classes()
    result = dict(boats_ordered=0, warships_ordered=0, first_warship_ms=None, sunk_by_ship=0,
                  first_sunk_ms=None, last_sunk_ms=None, boat_withdrawals=0, fish_changes=0,
                  sent_back_15s=0, moved_again_15s=0, escort_orders=0, escort_reserve=0)
    deposits = unknown = False
    income = 0
    # Measure a hull from its logged launch. A saved game can start
    # with boats afloat whose earlier trips are absent from the log.
    catch, lost, distance = {}, [], []
    launches, upgrades = set(), set()
    no_dock = 0
    moved, returned, affected = {}, {}, set()
    for line in lines:
        if not any(tag in line for tag in ("- deposit ", "- fish.delivery ", "vessel.created ", "vessel.swapped ",
                                           "next.cmd train ", "next.death unit=boat ",
                                           "classic_lua sea.", "next.cmd gather ")):
            continue
        if not (event := TRACE.match(line)) or int(event[2]) != seat:
            continue
        ms, msg = int(event[1]), event[3]
        if ms < start or (end is not None and ms > end):
            continue
        if "classic_lua vessel.created " in msg:
            fields = game_log.kv(msg)
            if fields.get("name") in boats and "id" in fields:
                launches.add(fields["id"])
                catch.setdefault(fields["id"], 0)
        elif "classic_lua vessel.swapped " in msg:
            fields = game_log.kv(msg)
            if fields.get("name") in boats and "id" in fields:
                # The upgrade also emits a creation. Treat a missing
                # launch or a legacy swap without the old ID as unknown.
                new = fields["id"]
                upgrades.add(new)
                prior = catch.pop(fields.get("old"), None)
                catch[new] = None if prior is None else prior + (catch.get(new) or 0)
        elif msg.startswith(("- deposit ", "- fish.delivery ")):
            deposits = True
            fields = game_log.kv(msg)
            if fields["res"] == "2":
                if "cls" not in fields:
                    unknown = True
                elif fields["cls"] in local_bank.fishing_classes():
                    income += int(fields["amount"])
                    if catch.get(fields["unit"]) is not None:
                        catch[fields["unit"]] += int(fields["amount"])
                returned.pop(fields["unit"], None)
        elif order := recovery.accepted_train(line, seat):
            _, tech, count = order
            name = units.get(tech)
            if name in boats:
                result["boats_ordered"] += count
            elif name in warships:
                result["warships_ordered"] += count
                if result["first_warship_ms"] is None:
                    result["first_warship_ms"] = ms
        elif msg.startswith("next next.death unit=boat "):
            if game_log.off_map_citizen(line):
                continue
            fields = game_log.kv(msg)
            # Older drop= fields only measure land storage.
            if "dock" in fields:
                d = int(fields["dock"])
                if d < 0:
                    no_dock += 1
                else:
                    distance.append(d)
            delivered = catch.pop(fields.get("id"), None)
            if delivered is not None:
                lost.append(delivered)
            killer = fields.get("killer", "").split(":")
            if len(killer) > 1 and killer[1] in warships:
                result["sunk_by_ship"] += 1
                if result["first_sunk_ms"] is None:
                    result["first_sunk_ms"] = ms
                result["last_sunk_ms"] = ms
        elif msg.startswith(("next next.print classic_lua sea.withdraw ", "- next.print classic_lua sea.withdraw ")):
            boat = game_log.kv(msg)["boat"]
            result["boat_withdrawals"] += 1
            last = returned.pop(boat, None)
            if last is not None and 0 <= ms - last <= 15_000:
                result["moved_again_15s"] += 1
            affected.add(boat)
            moved[boat] = ms
        elif moved and msg.startswith("next next.cmd gather "):
            fields = game_log.kv(msg)
            if fields.get("result") != "ok" or fields.get("n") != "1" or "first" not in fields:
                continue
            boat = fields["first"]
            last = moved.pop(boat, None)
            if last is not None and 0 <= ms - last <= 15_000:
                result["sent_back_15s"] += 1
                returned[boat] = ms
        elif msg.startswith("next next.print classic_lua sea.change "):
            result["fish_changes"] += 1
        elif msg.startswith("next next.print classic_lua sea.fund "):
            result["escort_orders"] += 1
            result["escort_reserve"] += int(game_log.kv(msg)["reserve"])
    result["boats_moved"] = len(affected)
    result["fishing_food"] = income if deposits and not unknown else None
    complete = result["fishing_food"] is not None
    result["fishing_launches"] = len(launches - upgrades)
    result["fishing_upgrades"] = len(upgrades)
    result["boats_lost_since_launch"] = len(lost)
    result["lost_without_delivery"] = lost.count(0) if complete and lost else None
    result["median_food_before_loss"] = median(lost) if complete and lost else None
    result["losses_without_dock"] = no_dock if distance or no_dock else None
    result["median_dock_distance_at_loss"] = median(distance) if distance else None
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--player", type=int, required=True)
    parser.add_argument("--from-ms", type=int, default=0)
    parser.add_argument("--through-ms", type=int)
    args = parser.parse_args()
    print(json.dumps(summary(game_log.path_lines(args.log), args.player,
                             args.through_ms, start=args.from_ms), indent=2))
