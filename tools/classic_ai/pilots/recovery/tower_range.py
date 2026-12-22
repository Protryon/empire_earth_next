"""Check Classic's tower upgrade, actual range and combat on matched starts."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import granary_pairs
import game_log
import worker_orders


def read(lines, seat, end, *, candidate, verify_spending=False):
    """Require a single paid improvement and an observed increase in live range."""
    order = completed = sample = cost = paid = original = None
    balance = None
    recorded = None
    stats = {}
    towers = kills = civilian = boats = long_range = 0
    killer = f"killer={seat}:b_guard_tower_"
    own = f" p{seat} "
    for line in lines:
        if "guard_tower_" not in line and not (candidate and recorded is None and own in line):
            continue
        event = worker_orders.EVENT.match(line)
        if not event or int(event[1]) > end:
            continue
        ms, player, verb = int(event[1]), int(event[2]), event[4]
        body, _, stock = event[5].partition(" | ")
        # The range observation can precede an affordable purchase by many
        # deposits. Compare adjacent balances, never the old quote.
        if player == seat and order is None and stock and not body.startswith("classic_lua tower.range "):
            stone = game_log.kv(stock).get("s")
            if stone is not None:
                balance = ms, int(stone)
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
            if order is None:
                sample, original = d, reach
            else:
                if int(d["level"]) <= int(d["max"]):
                    raise ValueError(f"unpaid class after improvement at {ms}")
                # The order can transfer to newly promoted towers. Only
                # compare observations of the same class so an epoch's
                # natural range increase cannot pass for the improvement.
                if completed is None and reach > stats.get(d["class"], reach):
                    completed = ms
            stats[d["class"]] = reach
        elif body.startswith("classic_lua tower.range "):
            d = game_log.kv(body)
            if order is not None or sample is None or any(
                    sample[key] != d[key] for key in ("class", "id", "level")):
                raise ValueError(f"unexpected purchase at {ms}")
            if balance is None or not 0 <= ms - balance[0] < 5000:
                raise ValueError(f"missing recent stone balance at {ms}")
            order = ms
            food, wood, cost, gold, iron = game_log.five(d["price"])
            paid = balance[1] - int(game_log.kv(stock)["s"])
            if food or wood or gold or iron or cost <= 0 or paid <= 0 or abs(cost - paid) > 1:
                raise ValueError(f"unexpected tower debit at {ms}")
    if candidate and (completed is None or not 0 < completed - order < 70_000):
        raise ValueError("expected the tower to gain range within 70 seconds of payment")
    if candidate and verify_spending and recorded != paid:
        raise ValueError(f"debited {paid} stone but recorded {recorded} in the next spending report")
    ranges = "/".join(f"{k.removeprefix('b_guard_tower_')}={v}" for k, v in stats.items())
    return dict(order_ms=order, stone_quote=cost, stone_debited=paid, stone_reported=recorded,
                increase_seen_ms=completed, range_before=original, ranges=ranges,
                tower_starts=towers, unit_kills=kills, at_least_five_tiles=long_range,
                citizen_kills=civilian, boat_kills=boats)


def purchase_tick(pair, order, spacing):
    """A civilization bonus can affect tower spacing before the purchase.

    In that case compare with a third run. Its placement change must
    explain the original divergence and it must match until payment.
    """
    (before, old_log), (after, new_log) = pair
    first = after["first_changed_tick_ms"]
    if not first or int(first) >= order or spacing is None:
        return first
    seed = before["seed"]
    middle = spacing / seed
    prices = granary_pairs.bank.exchange.prices()
    rows = list(granary_pairs.compare(old_log.parent, middle, prices, modules=("build.lua",)))
    if rows[1][0]["first_changed_tick_ms"] != int(first):
        raise ValueError(f"placement alone did not explain the first change on {seed}")
    rows = list(granary_pairs.compare(middle, new_log.parent, prices, modules=("civ.lua",)))
    return rows[1][0]["first_changed_tick_ms"]


def building_losses(lines, seat, end, expected):
    """Split the engine's loss total into completed buildings and foundations."""
    losses = Counter()
    farms = {}
    for line in lines:
        if f" p{seat} cp building.lost " not in line:
            continue
        event = worker_orders.EVENT.match(line)
        if not event:
            raise ValueError(f"malformed building loss: {line!r}")
        ms = int(event[1])
        if ms > end:
            break
        d = game_log.kv(event[5])
        if d["built"] not in ("0", "1"):
            raise ValueError(f"invalid construction state: {line!r}")
        name = d["unit"]
        category = ("tower" if name.startswith("b_guard_tower_") else
                    "wall" if name.startswith(("b_wall", "b_gate")) else
                    "farm" if name in ("b_farm", "b_robotic_farm") else
                    "granary" if name in ("b_granary", "b_granary_improved") else
                    "settlement" if name == "b_settlement" else "other")
        stage = "finished" if d["built"] == "1" else "unfinished"
        losses[stage] += 1
        losses[f"{stage}_{category}"] += 1
        enemy = int(d["last_owner"]) == 3 - seat
        if enemy:
            losses[f"{stage}_enemy"] += 1
        if category == "farm" and stage == "unfinished":
            site = (int(d["x"]), int(d["y"]))
            if site in farms:
                previous, attacked = farms[site]
                losses["repeat_farm_site"] += 1
                if attacked and enemy and ms - previous <= 120_000:
                    losses["repeat_farm_under_fire"] += 1
            farms[site] = ms, enemy
    if losses["finished"] + losses["unfinished"] != expected:
        raise ValueError(f"incomplete building loss log for p{seat} at {end}")
    fields = ("enemy", "tower", "wall", "farm", "granary", "settlement", "other")
    keys = ["repeat_farm_site", "repeat_farm_under_fire"]
    for stage in ("finished", "unfinished"):
        keys.append(stage)
        keys.extend(f"{stage}_{field}" for field in fields)
    return {key: losses[key] for key in keys}


def compare(inputs, verify_spending, *, spacing=None, losses=None, both_upgrade=False):
    # Mining demand can change assignments before the tower is affordable.
    # For that experiment check the purchase in both games independently.
    for pair in granary_pairs.score_pairs(inputs):
        for i, (position, log) in enumerate(pair):
            fields = {key: position[key] for key in ("seed", "seat", "policy", "last_sample_ms")}
            record = read(game_log.path_lines(log), int(fields["seat"]), int(fields["last_sample_ms"]),
                          candidate=both_upgrade or i == 1, verify_spending=verify_spending)
            if i and not both_upgrade:
                tick = purchase_tick(pair, record["order_ms"], spacing)
                granary_pairs.check_change(record["order_ms"], tick, fields["seed"])
            if losses is not None:
                count = int(position["lost_buildings"])
                detail = building_losses(game_log.path_lines(log), int(fields["seat"]),
                                         int(fields["last_sample_ms"]), count)
                losses.append(dict(**fields, lost_buildings=count, **detail))
            yield dict(**fields, **record)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scores", action="append", nargs=3, type=Path, required=True,
                        metavar=("CSV", "CONTROL", "CANDIDATE"))
    parser.add_argument("--verify-spending", action="store_true",
                        help="require the first payment to appear in the next improvement spending period")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--spacing-control", type=Path,
                      help="require a placement-only run to verify any change before purchase")
    mode.add_argument("--both-upgrade", action="store_true",
                      help="check both purchases independently when testing how the AI funds the upgrade")
    parser.add_argument("--losses", type=Path, help="write a breakdown of buildings lost at the same cutoff")
    args = parser.parse_args()
    detail = [] if args.losses else None
    rows = list(compare(args.scores, args.verify_spending, spacing=args.spacing_control, losses=detail,
                        both_upgrade=args.both_upgrade))
    if args.losses:
        granary_pairs.write(args.losses, detail)
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
