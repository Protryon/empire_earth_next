"""Follow Classic tower orders, including the IDs assigned during later upgrades."""

import argparse
from collections import defaultdict
import csv
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import game_log

EVENT = re.compile(
    r"EE-(?:GAME|AI) (\d+) p(\d+) "
    r"(?:(?:next|-) next\.print classic_lua tower\.(place|outpost|claim|built|swap) "
    r"|(combat hit|cp building\.lost) )"
)
FIELDS = ("player", "order_ms", "order", "foundation", "site", "mine", "covered", "builder",
          "built_ms", "upgrades", "last_id", "first_hit_ms", "hits", "later_id_hits",
          "lost_ms", "built_at_loss")


def towers(lines, *, player=None, through_ms=None):
    """Use only explicit ID links. A rebuild on the same tile is a separate order."""
    orders = []
    successors = {}
    predecessors = set()
    built = {}
    lost = {}
    hits = defaultdict(list)
    for line in lines:
        event = EVENT.match(line)
        if not event:
            continue
        ms, seat = int(event[1]), int(event[2])
        if player is not None and seat != player:
            continue
        if through_ms is not None and ms > through_ms:
            continue
        name = event[3] or event[4]
        data = game_log.kv(line[event.end():].partition(" |")[0])
        if name == "combat hit":
            hits[seat, int(data["source"])].append(ms)
        elif name == "swap":
            key = seat, int(data["old"])
            new = seat, int(data["new"])
            if key in successors or new in predecessors or key == new:
                raise ValueError(f"conflicting tower upgrade for player {seat} at {ms}")
            successors[key] = new
            predecessors.add(new)
        elif name == "built":
            built.setdefault((seat, int(data["id"])), ms)
        elif name == "cp building.lost":
            if data["unit"].startswith("b_guard_tower_"):
                lost[seat, int(data["id"])] = ms, int(data["built"])
        else:
            orders.append((ms, seat, name, data))

    # The AI may receive a swap callback after the first shot under the
    # new ID. Resolve the whole chain before counting hits or losses.
    seen = set()
    for start, seat, name, data in orders:
        uid = int(data["id"])
        key = seat, uid
        completed = first = loss = was_built = None
        count = later = swaps = 0
        while True:
            if key in seen:
                raise ValueError(f"repeated tower ID for player {seat} at {start}")
            seen.add(key)
            if key in built and completed is None:
                completed = built[key]
            if key in lost:
                loss, was_built = lost[key]
            for at in hits.get(key, ()):
                if at >= start and (loss is None or at <= loss):
                    count += 1
                    later += int(key[1] != uid)
                    if first is None or at < first:
                        first = at
            if key not in successors:
                break
            key = successors[key]
            swaps += 1
        yield dict(player=seat, order_ms=start, order=name, foundation=uid, site=data["site"],
                   mine=data.get("mine"), covered=data.get("covered"), builder=data.get("builder"),
                   built_ms=completed, upgrades=swaps, last_id=key[1], first_hit_ms=first,
                   hits=count, later_id_hits=later, lost_ms=loss, built_at_loss=was_built)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--player", type=int)
    parser.add_argument("--through-ms", type=int)
    args = parser.parse_args()
    out = csv.DictWriter(sys.stdout, fieldnames=FIELDS)
    out.writeheader()
    try:
        out.writerows(towers(game_log.path_lines(args.log), player=args.player, through_ms=args.through_ms))
    except ValueError as err:
        parser.error(str(err))


if __name__ == "__main__":
    main()
