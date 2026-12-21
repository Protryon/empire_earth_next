"""Count building losses and nearby hits in AI game logs.

Optional tower_orders and measure_repairs patches in pilots/territory
add orders and estimated coverage at placement time. The probes cannot
tell whether a tower was completed or actually fired.
"""
import argparse
from bisect import bisect_right
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import game_log

EVENT = re.compile(
    r"EE-AI (\d+) p(\d+) (?:\S+ next\.print )?"
    r"(G\.request|G\.start|G\.crew|J\.maintain|cp building\.lost|combat hit) (.*)"
)


def numbers(value):
    return tuple(map(int, value.split(",")))


def covers(site, target, radius):
    x, y = site
    a, b = target
    return (x - a) ** 2 + (y - b) ** 2 <= radius ** 2


def building_losses(losses, hits):
    # Join on victim ID as several plots can disappear in a single tick.
    # The last attacker can be stale. HitPass dispatches a kill before
    # writing the new HP, so a lethal hit can leave positive HP in this
    # trace. Compare it to the final damage, which excludes overkill.
    by_type = defaultdict(Counter)
    for events in hits.values():
        events.sort(key=lambda hit: hit[0])
    for ms, fields in losses:
        counts = by_type[fields["unit"]]
        counts["lost"] += 1
        counts["unfinished"] += fields["built"] == "0"
        events = hits.get(fields["id"], ())
        i = bisect_right(events, ms, key=lambda hit: hit[0])
        if i and ms == events[i - 1][0]:
            counts["same_ms_hit"] += 1
            counts["same_ms_hp_match"] += int(fields["hp"]) == events[i - 1][1]
        elif i and ms - events[i - 1][0] <= 250:
            counts["prior_250ms_hit"] += 1
        elif int(fields["last_owner"]) > 0:
            counts["last_attacker_only"] += 1
        else:
            counts["unattributed"] += 1
    return {name: dict(counts) for name, counts in by_type.items()}


def territory_summary(lines, player, through_ms=None):
    requests = 0
    pending = site = None
    towers, crews, repairs = Counter(), Counter(), Counter()
    held, targets = Counter(), set()
    losses, hits = [], defaultdict(list)
    for line in lines:
        match = EVENT.match(line)
        if not match:
            continue
        ms = int(match[1])
        if through_ms is not None and ms > through_ms:
            continue
        kind = match[3]
        seat = int(match[2])
        if kind == "combat hit":
            # Emitted from the attacker's perspective, including projectiles.
            fields = game_log.kv(match[4])
            if seat != player and int(fields["owner"]) == player:
                hits[fields["victim"]].append((ms, int(fields["hp"])))
            continue
        if seat != player:
            continue
        fields = game_log.kv(match[4])
        if kind == "cp building.lost":
            losses.append((ms, fields))
        elif kind == "G.request":
            requests += 1
            pending = fields
        elif kind == "G.start":
            site = numbers(fields["site"])
            placed = ms
            radius = int(fields["range"])
            _, nearby, new = numbers(fields["labor"])
            towers["starts"] += 1
            towers["without_gatherers"] += nearby == 0
            towers["gatherers_in_range"] += nearby
            towers["newly_covered_gatherers"] += new
            # Only one request for this class can be queued. An epoch
            # transition can drop it before construction starts.
            if pending and pending["class"] == fields["class"]:
                towers["paired"] += 1
                towers["request_in_range"] += covers(site, numbers(pending["pos"]), radius)
            pending = None
        elif kind == "G.crew":
            if site is None or ms != placed:
                raise ValueError(f"crew without a matching tower start at {ms}")
            guarded = int(fields["guarded"])
            before, after = numbers(fields["gap"])
            crews["observations"] += 1
            crews["protected_site"] += guarded
            crews["new_site"] += not guarded and covers(site, numbers(fields["pos"]), radius)
            crews["missing_route"] += before < 0
            crews["protected_road"] += before == 0
            crews["improved_road"] += before > after >= 0
            crews["new_road"] += before > 0 and after == 0
        else:
            towers_here, soldiers, foes = numbers(fields["guard"])
            repairs["considered"] += 1
            if int(fields["hold"]):
                repairs["held"] += 1
                held[fields["type"]] += 1
                targets.add(int(fields["b"]))
            if int(fields["dist"]) > 144 and foes > soldiers + min(2, towers_here):
                repairs["long_overrun"] += 1
                repairs["long_overrun_covered"] += numbers(fields["home"])[3] == 0
    result = dict(player=player)
    if losses:
        result["building_losses"] = building_losses(losses, hits)
    if towers or requests:
        result["towers"] = dict(towers, requests=requests)
        result["crews"] = dict(crews)
    if repairs:
        result["repairs"] = dict(repairs, held_targets=len(targets), held_by_type=dict(held))
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--player", required=True, type=int)
    parser.add_argument("--through-ms", type=int, help="include events up to this game time, inclusive")
    args = parser.parse_args()
    print(json.dumps(territory_summary(game_log.path_lines(args.log), args.player, args.through_ms), indent=2))
