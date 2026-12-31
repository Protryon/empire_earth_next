"""Follow an original siege formation and both sides' receipts at known mines.

For an optional comparison, locate the first strategy.metal order in the
candidate, then match the original same-seat roster in the reference. Include
all gold and iron sites reported before departure, even when neither side
logged a hit there. Never infer ownership or production from damage.
"""
import argparse
import csv
from collections import Counter
from dataclasses import dataclass
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_deliveries as deliveries
import supply

game_log = deliveries.game_log
MINUTE = 60_000
RADIUS = 8


@dataclass(frozen=True)
class Column:
    ms: int
    player: int
    rival: int
    group: int
    mine: int
    kind: str
    x: int
    y: int
    building: int


def events(lines, tags):
    for line in lines:
        if not any(tag in line for tag in tags):
            continue
        match = deliveries.orders.EVENT.match(line)
        if match:
            body = match[5].partition(" |")[0].removeprefix("classic_lua ")
            yield int(match[1]), int(match[2]), match[4], body, game_log.kv(body)


def first_order(lines, player):
    for ms, who, verb, body, data in events(lines, (" strategy.metal ",)):
        if who == player and verb == "next.print" and body.startswith("strategy.metal "):
            x, y = map(int, data["at"].split(","))
            return Column(ms, who, int(data["enemy"]), int(data["id"]), int(data["ore"]),
                          data["kind"], x, y, int(data["building"]))
    raise ValueError(f"no recorded mine objective for player {player}")


def positions(lines, order):
    """Freeze the set of mines before either attack can affect scouting."""
    known = {order.mine: (order.kind, order.x, order.y)}
    for ms, who, verb, body, data in events(lines, (" supply.mines ",)):
        if ms >= order.ms:
            break
        if who not in (order.player, order.rival) or verb != "next.print" or not body.startswith("supply.mines "):
            continue
        if data["kind"] not in ("iron", "gold"):
            continue
        for site in supply.mines([(ms, "supply.mines", data)]):
            info = site["kind"], site["x"], site["y"]
            if known.setdefault(site["patch"], info) != info:
                raise ValueError(f"conflicting coordinates for mine {site['patch']}")
    return known


def roster(lines, order):
    members = {}
    count = None
    for ms, who, verb, body, data in events(lines, (" army.march ",)):
        if ms > order.ms:
            break
        if ms != order.ms or who != order.player or verb != "next.print" or not body.startswith("army.march "):
            continue
        if int(data["id"]) != order.group:
            continue
        if count is None:
            count = int(data["n"])
        if int(data["n"]) != count or int(data["at"]) != len(members) + 1:
            raise ValueError("inconsistent formation segments")
        for pair in data["ids"].split(","):
            unit, name = pair.split(":")
            members[int(unit)] = name
    if not members or len(members) != count:
        raise ValueError("missing or incomplete formation at departure")
    return members


def closest(known, x, y):
    """Assign an event once, breaking equal distances by mine ID."""
    if x < 0 or y < 0:
        return None
    dist, patch = min(((mx - x)**2 + (my - y)**2, key) for key, (_, mx, my) in known.items())
    return patch if dist <= RADIUS**2 else None


def combat(lines, order, members, known, stop):
    # Keep a separate live lookup. Upgrades can give a soldier a different
    # ID even after it has been assigned to a different formation.
    live = members.copy()
    tally = {patch: Counter() for patch in known}
    fallen, strikes = set(), {}
    at = None
    tags = (" army.swap ", " combat hit ", " cp building.lost ")
    for ms, who, verb, body, data in events(lines, tags):
        if ms < order.ms:
            continue
        if ms > stop:
            break
        if ms != at:
            strikes.clear()
            at = ms
        if who == order.player and verb == "next.print" and body.startswith("army.swap "):
            old = int(data["old"])
            if old in live:
                live[int(data["new"])] = live.pop(old)
        elif who == order.player and verb == "hit" and int(data["owner"]) == order.rival:
            source = int(data["source"])
            damage = int(data["hp"])
            if damage <= 0:
                continue
            strikes[int(data["victim"]), source] = damage
            if source not in live:
                continue
            exact = int(data["victim"]) == order.building
            patch = order.mine if exact else closest(known, int(data["x"]), int(data["y"]))
            if patch is not None:
                tally[patch]["hits"] += 1
                tally[patch]["objective_hits"] += int(exact)
                tally[patch]["siege_hits"] += int(live[source].startswith(("gun_siege", "gun_artillery")))
        elif who == order.rival and verb == "building.lost":
            victim = int(data["id"])
            if victim in fallen or int(data.get("last_owner", -1)) != order.player:
                continue
            # A building can disappear on an upgrade, removal or capture.
            # Only credit the matching lethal hit on this simulation tick.
            last = int(data.get("last", -1))
            if strikes.get((victim, last), 0) < max(1, int(data["hp"])):
                continue
            fallen.add(victim)
            exact = victim == order.building
            patch = order.mine if exact else closest(known, int(data["x"]), int(data["y"]))
            if patch is None:
                continue
            row = tally[patch]
            row["player_buildings"] += 1
            if last in live:
                row["column_buildings"] += 1
                row["objective_finished"] += int(exact)
                if data["built"] != "1":
                    row["foundations"] += 1
                    continue
                row["towers"] += int(data["unit"].startswith("b_guard_tower_"))
                row["drops"] += int(data["unit"] in ("b_settlement", "b_town_center", "b_capitol"))
    return tally


def observe(lines, order, known, stop):
    if stop < order.ms:
        raise ValueError("observation ends before the order")
    members = roster(lines, order)
    hits = combat(lines, order, members, known, stop)
    sites = {}
    for seat in (order.player, order.rival):
        readings, traced = deliveries.read(lines, seat, through_ms=stop, known=known)
        if not traced:
            raise ValueError(f"missing deposit trace for player {seat}")
        sites[seat] = readings
    observations = {}
    for patch, (kind, x, y) in sorted(known.items()):
        row = dict(player=order.player, rival=order.rival, start=order.ms, stop=stop, group=order.group,
                   units=len(members), patch=patch, kind=kind, x=x, y=y, objective=int(patch == order.mine))
        for prefix, seat in (("our", order.player), ("their", order.rival)):
            site = sites[seat][patch]
            prior = site.totals(max(0, order.ms - 5*MINUTE), order.ms-1, traced=True)
            post = site.totals(order.ms, stop, traced=True)
            row[prefix + "_before"] = prior["credited"]
            row[prefix + "_delivered"] = post["credited"]
            row[prefix + "_later"] = post["later_credited"]
        for field in ("hits", "siege_hits", "objective_hits", "player_buildings", "column_buildings",
                      "objective_finished", "foundations", "towers", "drops"):
            row[field] = hits[patch][field]
        observations[patch] = row
    return members, observations


def history(lines, stop):
    """Check both armies' commands and samples before the first objective."""
    for line in lines:
        if not any(tag in line for tag in (" next.cmd ", " next.members ", " sample epoch=")):
            continue
        if not line.startswith(("EE-GAME ", "EE-AI ")):
            continue
        if int(line.split(None, 2)[1]) >= stop:
            return
        yield line.rstrip()


def compare(current, player, minutes, reference=None):
    """Use complete elapsed windows. Reject different armies or unmatched prior loads."""
    if minutes < 1:
        raise ValueError("need a positive window")
    order = first_order(current, player)
    if reference is not None:
        pairs = zip_longest(history(current, order.ms), history(reference, order.ms))
        if any(a != b for a, b in pairs):
            raise ValueError("different commands or samples before departure")
    known = positions(current, order)
    stop = order.ms + minutes*MINUTE
    rows = []
    members, first = None, None
    for label, lines in (("current", current), ("previous", reference)):
        if lines is None:
            continue
        complete = {line.split()[2] for line in lines
                    if line.startswith("EE-GAME ") and " sample epoch=" in line and int(line.split()[1]) >= stop}
        if not {f"p{player}", f"p{order.rival}"} <= complete:
            raise ValueError(f"incomplete {minutes}-minute observation for {label}")
        group, data = observe(lines, order, known, stop)
        if first is None:
            members, first = group, data
        elif group != members or positions(lines, order) != known:
            raise ValueError("different starting formation or set of known mines")
        for patch, record in data.items():
            for key in ("our_before", "their_before"):
                if record[key] != first[patch][key]:
                    raise ValueError("different receipts before departure")
            rows.append(dict(policy=label, **record))
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--player", required=True, type=int)
    parser.add_argument("--reference", type=Path)
    parser.add_argument("--minutes", type=int, default=20)
    args = parser.parse_args()
    try:
        reference = list(game_log.path_lines(args.reference)) if args.reference else None
        rows = compare(list(game_log.path_lines(args.log)), args.player, args.minutes, reference)
    except ValueError as exc:
        parser.error(str(exc))
    writer = csv.DictWriter(sys.stdout, rows[0].keys(), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    main()
