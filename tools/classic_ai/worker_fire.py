"""Follow a single hostile unit through repeated citizen deaths and the first return hit."""

import argparse
from bisect import bisect_left
from collections import defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import worker_orders as orders

game_log = orders.game_log
WINDOW_MS = 5 * 60_000
RADIUS = 10
FIELDS = (
    "player", "enemy", "source", "killer", "kind", "start_ms", "stop_ms", "first_victim",
    "x", "y", "distance", "era", "job", "range", "foes", "own", "guard_distance", "guard_type", "tower",
    "last_hit_before_ms", "first_reply_ms", "last_death_ms", "deaths", "before_reply", "extra_before_reply",
)


def read(lines, through_ms=None):
    """Use both seats' damage records. The lethal receipt may follow the death in the log."""
    shots = defaultdict(list)
    victims = []
    end = 0
    for line, deleted in game_log.with_deletions(lines):
        if deleted or not (event := orders.EVENT.match(line)):
            continue
        ms, player = int(event[1]), int(event[2])
        if through_ms is not None and ms > through_ms:
            continue
        end = max(end, ms)
        if event[3] == "combat" and event[4] == "hit":
            hit = game_log.kv(event[5])
            owner = int(hit["owner"])
            if owner > 0 and player > 0 and player != owner and int(hit["hp"]) > 0:
                shots[player, owner, int(hit["victim"])].append((ms, int(hit["source"])))
        elif (death := game_log.CITIZEN_DEATH.match(line)) and not game_log.off_map_citizen(line):
            enemy = int(death[3])
            if enemy > 0 and player != enemy:
                victims.append((ms, player, enemy, game_log.kv(event[5])))
    for hits in shots.values():
        hits.sort()
    return shots, sorted(victims, key=lambda v: v[0]), end


def source_at(hits, ms):
    """Multiple shooters on one tick cannot be separated by the victim's ID alone."""
    index = bisect_left(hits, (ms,))
    source = None
    while index < len(hits) and hits[index][0] == ms:
        shooter = hits[index][1]
        if source is not None and shooter != source:
            return None
        source = shooter
        index += 1
    return source


def describe(player, enemy, source, death, start, stop, hits):
    guard = death.get("guard", "-1:-:0").split(":")
    kind = death["killer"].split(":")
    index = bisect_left(hits, (start,))
    previous = hits[index - 1][0] if index else None
    reply = hits[index][0] if index < len(hits) and hits[index][0] <= stop else None
    return dict(player=player, enemy=enemy, source=source, killer=kind[1], kind=kind[2],
                start_ms=start, stop_ms=stop, first_victim=int(death["id"]), x=int(death["x"]), y=int(death["y"]),
                distance=int(death.get("d", -1)), era=int(death.get("epoch", -1)), job=death.get("doing", "unknown"),
                range=int(death.get("kd", -1)), foes=int(death.get("foes", "-1").split("/")[0]),
                own=int(death.get("own", -1)), guard_distance=int(guard[0]), guard_type=guard[1],
                tower=int(death.get("tower", -1)), last_hit_before_ms=previous, first_reply_ms=reply,
                last_death_ms=start, deaths=0, before_reply=0, extra_before_reply=0)


def observe(lines, *, through_ms=None):
    """Open a window on the first loss. Attribute each matched death to just one window.

    A reply is positive damage by the victim's player to that same attacker.
    An allied shot, another victim of the same class or an issued attack order
    alone cannot establish a reply. Include a same-tick reply conservatively.
    """
    shots, victims, end = read(lines, through_ms)
    current, windows = {}, []
    unmatched = 0
    for ms, player, enemy, death in victims:
        victim = int(death.get("id", -1))
        source = source_at(shots.get((enemy, player, victim), ()), ms)
        if not source or victim < 0 or "x" not in death or "y" not in death:
            unmatched += 1
            continue
        key = player, enemy, source
        window = current.get(key)
        if (not window or ms > window["stop_ms"] or
                (int(death["x"]) - window["x"]) ** 2 + (int(death["y"]) - window["y"]) ** 2 > RADIUS ** 2):
            window = describe(player, enemy, source, death, ms, min(ms + WINDOW_MS, end), shots.get(key, ()))
            current[key] = window
            windows.append(window)
        window["last_death_ms"] = ms
        window["deaths"] += 1
        if window["first_reply_ms"] is None or ms < window["first_reply_ms"]:
            window["before_reply"] += 1
            window["extra_before_reply"] = window["before_reply"] - 1
    return windows, unmatched


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--through-ms", type=int, help="only consider observations up to this simulation time")
    args = parser.parse_args()
    rows, unmatched = observe(game_log.path_lines(args.log), through_ms=args.through_ms)
    print(f"{sum(w['deaths'] for w in rows)} matched citizen deaths, {unmatched} unmatched", file=sys.stderr)
    writer = csv.DictWriter(sys.stdout, FIELDS, lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    main()
