"""Count building losses, deferred repairs and tower site choices in AI game logs.

Optional tower_orders and measure_repairs patches in pilots/territory
add orders and estimated coverage at placement time. For targeted towers,
join the original foundation ID to recorded damage and losses. Upgrades
can change IDs and builders can reuse a site. A quiet tower with no
loss record has unknown completion status.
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
    r"EE-AI (\d+) p(\d+) (?:\S+ next\.(?:print|cmd) )?"
    r"(G\.request|G\.start|G\.crew|G\.response|J\.maintain|cp building\.lost|combat hit|build"
    r"|classic_lua (?:repair\.wait|tower\.guard|build\.(?:start|resume|drop))) (.*)"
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
    waits, deferred = Counter(), {}
    choices, mines = Counter(), set()
    chosen_at = choice = foundation = None
    guards = {}
    response = defaultdict(Counter)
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
            elif seat == player and fields.get("source") in guards:
                guard = guards[fields["source"]]
                guard.setdefault("first_damage_ms", ms)
                guard["damage"] += int(fields["hp"])
            continue
        if seat != player:
            continue
        fields = game_log.kv(match[4])
        if kind == "cp building.lost":
            losses.append((ms, fields))
            if fields["id"] in guards:
                guards[fields["id"]].update(lost_ms=ms, built_at_loss=int(fields["built"]))
        elif kind == "classic_lua repair.wait":
            # The guard total already includes up to two towers.
            foes, guard = int(fields["foes"]), int(fields["guard"])
            waits["attempts"] += 1
            waits["exposed_trip"] += foes == 0
            waits["unguarded_site"] += foes > 0 and guard == 0
            waits["outnumbered_site"] += foes > guard > 0
            deferred.setdefault(fields["id"], ms)
        elif kind == "classic_lua tower.guard":
            choices["selections"] += 1
            mines.add(fields["target"])
            chosen_at, choice, foundation = ms, fields, None
        elif kind == "build" and chosen_at == ms:
            # Only an accepted build receipt uses b for the new foundation.
            # Do not associate a second order with the same site.
            if fields.get("result") == "ok" and foundation is None:
                foundation = fields["b"]
            else:
                chosen_at = None
        elif kind in ("classic_lua build.resume", "classic_lua build.drop"):
            chosen_at = None
        elif kind == "classic_lua build.start":
            # Site selection may fail to find a builder. Count a start
            # only when the next start in this update is a guard tower.
            if chosen_at == ms and match[4].startswith("b_guard_tower_"):
                choices["starts"] += 1
                if foundation is not None:
                    x, y = numbers(choice["site"])
                    guards[foundation] = dict(start_ms=ms, target=int(choice["target"]), x=x, y=y,
                                              workers=int(choice["workers"]), id=int(foundation), damage=0)
            chosen_at = None
        elif kind == "G.response":
            band = response["remote" if int(fields["remote"]) else "near"]
            band["calls"] += 1
            band["covered_site"] += int(fields["towers"]) > 0
            band["covered_road"] += int(fields["road"])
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
        elif kind == "J.maintain":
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
    if waits:
        result["repair_waits"] = dict(waits, buildings=len(deferred))
        if losses:
            lost = Counter(fields["unit"] for ms, fields in losses
                           if fields["id"] in deferred and ms >= deferred[fields["id"]])
            result["repair_waits"]["later_losses"] = dict(lost)
    if choices:
        result["tower_sites"] = dict(selections=choices["selections"], targets=len(mines), starts=choices["starts"])
    if guards:
        for uid, guard in guards.items():
            incoming = [ms for ms, _ in hits.get(uid, ()) if ms >= guard["start_ms"]]
            if incoming:
                guard["first_hit_ms"] = min(incoming)
        result["guard_towers"] = list(guards.values())
    if response:
        result["response"] = {band: dict(counts) for band, counts in response.items()}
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
